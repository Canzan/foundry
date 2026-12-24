//! The delivery sender: claim, send, record (ADR-EIP-002 decision 4).

use super::*;

/// Claim, send, record (ADR-EIP-002 decision 4).
pub(super) struct Sender {
    /// Names this worker as the claimant of every claim it takes (DIST-22).
    #[cfg(feature = "test-support")]
    pub(super) claimant: claimant_seam::Claimant,
    pub(super) claims: Arc<dyn DeliveryClaims>,
    pub(super) sweeps: Arc<dyn DeliverySweeps>,
    pub(super) events: Arc<dyn EventViewReads>,
    pub(super) credentials: Arc<dyn ConnectionCredentials>,
    pub(super) admin_mail: AdminMail,
    pub(super) project_mail: ProjectMail,
}

impl Sender {
    pub(super) async fn tick(
        &self,
        integrations: &Integrations,
        clock: &dyn Clock,
        lease: Duration,
    ) -> Result<(), foundry_store::StoreError> {
        for route_id in self.claims.routes_with_pending(SEND_BATCH).await? {
            let now = clock.now();
            let choose = |view: &ClaimView| head_of(view, now);
            let claimed = self.claims.claim(route_id, now, lease, &choose).await?;
            self.take(integrations, clock, claimed, now).await?;
        }
        for recipient in self.claims.recipients_with_pending(SEND_BATCH).await? {
            let now = clock.now();
            let choose = |view: &ClaimView| head_of(view, now);
            let claimed = self
                .claims
                .claim_email(recipient, now, lease, &choose)
                .await?;
            self.take(integrations, clock, claimed, now).await?;
        }
        Ok(())
    }

    /// Attempt the delivery a claim took, if it took one.
    pub(super) async fn take(
        &self,
        integrations: &Integrations,
        clock: &dyn Clock,
        claimed: ClaimOutcome,
        now: OffsetDateTime,
    ) -> Result<(), foundry_store::StoreError> {
        let ClaimOutcome::Claimed(claim) = claimed else {
            return Ok(());
        };
        #[cfg(feature = "test-support")]
        self.claimant.took(claim.claim_id);
        let attempt = Attempt {
            number: u32::try_from(claim.attempts).unwrap_or(1),
            started_at: now,
            jitter: Jitter::of(claim.id),
        };
        self.attempt(integrations, clock, claim, attempt).await
    }

    /// The give-up sweep: every delivery at or past its give-up time, holding
    /// no live lease, fails (a claim never takes one, so it is never attempted
    /// again).
    pub(super) async fn expire(&self, clock: &dyn Clock) -> Result<(), foundry_store::StoreError> {
        let expire = |due: &[PendingDelivery]| expiry_of(due, clock.now());
        let failed = self
            .sweeps
            .expire(clock.now(), ReasonCode::GaveUp24h.wire_name(), &expire)
            .await?;
        failed.iter().for_each(count_delivery);
        Ok(())
    }

    pub(super) async fn attempt(
        &self,
        integrations: &Integrations,
        clock: &dyn Clock,
        claim: ClaimedDelivery,
        attempt: Attempt,
    ) -> Result<(), foundry_store::StoreError> {
        let result = match self.events.delivery_context(claim.id).await? {
            Some(context) if context.route_kind == ChannelKind::Email.wire_name() => {
                self.send_email(integrations, clock, &context, attempt)
                    .await?
            }
            Some(context) => {
                self.send(integrations, clock, &context, claim.id, attempt)
                    .await?
            }
            None => skipped(ReasonCode::IssueGone),
        };
        let recorded = self
            .claims
            .record(claim.id, claim.claim_id, clock.now(), result)
            .await?;
        if let Some(tally) = recorded.tally() {
            count_delivery(tally);
        }
        if let RecordOutcome::ConnectionLost { lost, .. } = recorded {
            self.admin_mail
                .connection_lost(&lost, &integrations.settings().public_url)
                .await;
        }
        Ok(())
    }

    /// Send-time checks, then one post (outside any transaction).
    pub(super) async fn send(
        &self,
        integrations: &Integrations,
        clock: &dyn Clock,
        context: &DeliveryContext,
        delivery_id: i64,
        attempt: Attempt,
    ) -> Result<DeliveryResult, foundry_store::StoreError> {
        if context.route_paused {
            return Ok(skipped(ReasonCode::RoutePaused));
        }
        let Some(view) = event_view(integrations, context) else {
            return Ok(skipped(gone_reason(context)));
        };
        let level =
            ContentLevel::from_wire_name(&context.content_level).unwrap_or(ContentLevel::Summary);
        let lines = compose(&view, level);
        let kind = chat_kind(&context.route_kind);
        let channel = match (kind, context.connection_id) {
            (Some(kind), Some(connection_id)) => {
                self.channel(integrations, connection_id, kind).await?
            }
            _ => None,
        };
        let message = kind.and_then(|kind| encoded(kind, &lines));
        let outcome = match (channel, message) {
            (Some(channel), Some(message)) => {
                channel
                    .deliver(
                        &DestinationRef(context.destination_ref.clone()),
                        &message,
                        DeliveryKey(delivery_id),
                    )
                    .await
            }
            // No sender or no encoder for this route's kind on this replica:
            // a kind a newer release wrote (R-D7). A local fault, so the
            // delivery waits for a replica that can send it and nothing is
            // posted through another kind's adapter (ADR-EIP-008 d1).
            _ => ChannelOutcome::Transient {
                reason: ReasonCode::SecretUnavailable,
                retry_after: None,
            },
        };
        let settled =
            RetryPolicy::BACKOFF.settle(outcome, attempt, clock.now(), context.give_up_at);
        Ok(delivery_result(settled))
    }

    /// A member's project email (ADR-EIP-007 decision 3): the send-time
    /// checks through the pure [`email_gate`], then the email composed and
    /// sent through the project mail transport.
    pub(super) async fn send_email(
        &self,
        integrations: &Integrations,
        clock: &dyn Clock,
        context: &DeliveryContext,
        attempt: Attempt,
    ) -> Result<DeliveryResult, foundry_store::StoreError> {
        let Some(facts) = self.events.email_send_facts(context.delivery_id).await? else {
            return Ok(skipped(ReasonCode::ChoiceGone));
        };
        let scope = match email_gate(&email_facts(&facts)) {
            Ok(scope) => scope,
            Err(reason) => return Ok(skipped(reason)),
        };
        let Some(view) = event_view(integrations, context) else {
            return Ok(skipped(gone_reason(context)));
        };
        let public_url = &integrations.settings().public_url;
        let mut lines = compose_email(&view, scope, &format!("{public_url}{SETTINGS_PATH}"));
        // ADR-EIP-007 decision 5: the footer's signed stop link and the
        // one-click headers, for this one choice. A project email never goes
        // out without them: when no stop link can be built, it fails.
        let Some(stop) =
            self.project_mail
                .stop_links(public_url, facts.user_id, facts.project_id, &facts.event)
        else {
            return Ok(failed(ReasonCode::SecretUnavailable));
        };
        stop.attach(&mut lines);
        let mut email = encode_email(&facts.recipient, &lines);
        email.unsubscribe = Some(stop.unsubscribe());
        let sent = match self.project_mail.transport() {
            Some(transport) => transport.send(&email).await,
            None => Err(EmailTransportError::Transient),
        };
        Ok(email_result(sent, attempt, clock.now(), context.give_up_at))
    }

    /// The `kind` channel on the connection `connection_id`, when this
    /// Foundry can open its credential.
    pub(super) async fn channel(
        &self,
        integrations: &Integrations,
        connection_id: uuid::Uuid,
        kind: ChannelKind,
    ) -> Result<Option<Box<dyn DeliveryChannel>>, foundry_store::StoreError> {
        let Some(sealed) = self.credentials.sealed_credential(connection_id).await? else {
            return Ok(None);
        };
        match kind {
            ChannelKind::Slack => {
                let bot = integrations.slack_bot(connection_id, sealed);
                Ok(bot.map(|bot| Box::new(bot) as Box<dyn DeliveryChannel>))
            }
            ChannelKind::Matrix => {
                let homeserver = self.credentials.connection_address(connection_id).await?;
                let bot = homeserver.and_then(|homeserver| {
                    integrations.matrix_bot_at(connection_id, &homeserver, sealed)
                });
                Ok(bot.map(|bot| Box::new(bot) as Box<dyn DeliveryChannel>))
            }
            // Discord's send needs only the channel id and the token: the
            // server's facts are the catalogue's, never a send's (d3, d5).
            ChannelKind::Discord => {
                let bot = integrations.discord_bot_at(connection_id, sealed);
                Ok(bot.map(|bot| Box::new(bot) as Box<dyn DeliveryChannel>))
            }
            // An email never reaches here and a webhook has no connection.
            ChannelKind::Email | ChannelKind::Webhook => Ok(None),
        }
    }
}
