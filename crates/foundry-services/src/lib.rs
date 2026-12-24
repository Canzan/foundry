//! foundry-services — the shared application-service seam.
//!
//! Per DESIGN (`docs/feature/web-tier-extraction/design/architecture.md`
//! §"The shared application-service seam", ADR-W04 + ADR-W07) this crate is
//! the single, acyclic home for the use-case orchestration that BOTH the HTML
//! adapter (`foundry-app`) and the JSON adapter (`foundry-api`) call. It owns:
//!   - `Principal` (Human | Machine) — the unified authenticated actor.
//!   - `ServiceError` — the single source of truth for use-case failures,
//!     mapped to HTTP/JSON in foundry-api and to HTML in foundry-app.
//!   - the use-cases: `board::list_board_issues`, `issues::{create, change_state}`,
//!     `comments::{create, edit}`.
//!
//! Both adapters hold a [`Services`] handle (which owns the single
//! `Arc<Store>`) and call the use-cases as methods — they never name
//! `foundry_store::Store` themselves, which is what makes the
//! `foundry-api ⊀ foundry-store` `cargo-deny` ban (boundary-guard.md LAYER 2)
//! satisfiable on the real tree.

#![forbid(unsafe_code)]

use std::sync::Arc;

use foundry_store::Store;

/// The shared application-service handle both adapter crates hold.
///
/// This is the boundary seam (ADR-W04 / boundary-guard.md LAYER 2): the
/// adapter crates (`foundry-api`, and Feature B's `foundry-web`) hold a
/// `Services` — they NEVER name `foundry_store::Store` themselves, so the
/// `cargo-deny` `foundry-api ⊀ foundry-store` ban is satisfiable on the real
/// tree. `Services` owns the single `Arc<Store>` and exposes the use-cases as
/// methods that delegate to the free functions below; the only `Store`-typed
/// surface lives INSIDE this crate.
#[derive(Clone)]
pub struct Services {
    store: Arc<Store>,
}

impl Services {
    /// Wrap the composition root's shared `Arc<Store>`. Built once at boot in
    /// `foundry-app`'s composition and handed to both adapters via `FromRef`.
    pub fn new(store: Arc<Store>) -> Self {
        Services { store }
    }

    /// US-W05a board read — delegates to [`board::list_board_issues`].
    pub async fn list_board_issues(
        &self,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
    ) -> Result<Vec<BoardIssue>, ServiceError> {
        board::list_board_issues(&self.store, principal, team_slug, project_slug).await
    }

    /// US-W05c create-issue — delegates to [`issues::create_issue`].
    pub async fn create_issue(
        &self,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
        title: &str,
        description: &str,
    ) -> Result<CreatedIssue, ServiceError> {
        issues::create_issue(
            &self.store,
            principal,
            team_slug,
            project_slug,
            title,
            description,
        )
        .await
    }

    /// US-W05c change-state — delegates to [`issues::change_issue_state`]. The
    /// optional `after` neighbour key carries the board drop's target rank
    /// (card-ranking-within-status, ADR-002); the JSON API path passes `None`.
    pub async fn change_issue_state(
        &self,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
        number: i32,
        new_state: &str,
        after: Option<&str>,
    ) -> Result<BoardIssue, ServiceError> {
        issues::change_issue_state(
            &self.store,
            principal,
            team_slug,
            project_slug,
            number,
            new_state,
            after,
        )
        .await
    }

    /// US-W05c create-comment — delegates to [`comments::create_comment`].
    pub async fn create_comment(
        &self,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
        issue_number: i32,
        body: &str,
    ) -> Result<comments::CommentView, ServiceError> {
        comments::create_comment(
            &self.store,
            principal,
            team_slug,
            project_slug,
            issue_number,
            body,
        )
        .await
    }

    /// US-W05c edit-comment — delegates to [`comments::edit_comment`].
    #[allow(clippy::too_many_arguments)]
    pub async fn edit_comment(
        &self,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
        issue_number: i32,
        comment_id: uuid::Uuid,
        new_body: &str,
    ) -> Result<comments::CommentView, ServiceError> {
        comments::edit_comment(
            &self.store,
            principal,
            team_slug,
            project_slug,
            issue_number,
            comment_id,
            new_body,
        )
        .await
    }

    /// issue-change-history program feed (US-03) — delegates to
    /// [`issues::list_issue_change_history`]. Membership-authz gated then reads
    /// the SAME `list_issue_changes` rows the human timeline renders, oldest→
    /// newest (ADR-002 §2). A foreign/absent issue is refused non-enumerably.
    pub async fn list_issue_change_history(
        &self,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
        number: i32,
    ) -> Result<Vec<issues::IssueChangeHistoryEntry>, ServiceError> {
        issues::list_issue_change_history(&self.store, principal, team_slug, project_slug, number)
            .await
    }

    /// US-W05b per-request `jti` denylist read — delegates to
    /// [`auth::resolve_active_token`]. The ONLY store touch the token-auth
    /// extractor needs, routed through `Services` so `foundry-api` never names
    /// `foundry_store::Store` for it.
    pub async fn resolve_active_token(
        &self,
        jti: uuid::Uuid,
        now: time::OffsetDateTime,
    ) -> Result<auth::ActiveMachineToken, ServiceError> {
        auth::resolve_active_token(&self.store, jti, now).await
    }

    /// US-MT01/US-MT04 mint a machine token — delegates to
    /// [`tokens::mint_token`]. The signer is PASSED IN (DD4), never stored in
    /// `Services`; it is confined to the mint call path.
    pub async fn mint_token(
        &self,
        signer: &foundry_auth::MachineTokenSigner,
        principal: &Principal,
        input: tokens::MintInput,
    ) -> Result<tokens::MintedToken, ServiceError> {
        tokens::mint_token(&self.store, signer, principal, input).await
    }

    /// US-MT02/US-MT06 list the workspace's issued tokens — delegates to
    /// [`tokens::list_tokens`]. No value field on the returned views.
    pub async fn list_tokens(
        &self,
        principal: &Principal,
    ) -> Result<Vec<tokens::TokenView>, ServiceError> {
        tokens::list_tokens(&self.store, principal).await
    }

    /// US-MT03 revoke a machine token — delegates to [`tokens::revoke_token`].
    /// Workspace-isolated, idempotent; effectiveness is the SHIPPED denylist.
    pub async fn revoke_token(
        &self,
        principal: &Principal,
        jti: uuid::Uuid,
    ) -> Result<(), ServiceError> {
        tokens::revoke_token(&self.store, principal, jti).await
    }

    /// US-TMA01 list the workspace's tokens through the JSON route's
    /// `{team}/{project}` address — delegates to [`tokens::list_project_tokens`]
    /// (admin gate, then the address must be live, else `NotFound`).
    pub async fn list_project_tokens(
        &self,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
    ) -> Result<Vec<tokens::TokenView>, ServiceError> {
        tokens::list_project_tokens(&self.store, principal, team_slug, project_slug).await
    }

    /// US-TMA02/03 revoke a token through the JSON route's `{team}/{project}`
    /// address — delegates to [`tokens::revoke_project_token`].
    pub async fn revoke_project_token(
        &self,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
        jti: uuid::Uuid,
    ) -> Result<(), ServiceError> {
        tokens::revoke_project_token(&self.store, principal, team_slug, project_slug, jti).await
    }

    /// team-membership `GET /teams` — delegates to [`teams::list_teams`].
    pub async fn list_teams(
        &self,
        principal: &Principal,
    ) -> Result<teams::TeamsIndex, teams::TeamError> {
        teams::list_teams(&self.store, principal).await
    }

    /// team-membership `POST /teams/default` — delegates to
    /// [`teams::set_default_team`].
    pub async fn choose_default_team(
        &self,
        principal: &Principal,
        raw_team_slug: &str,
    ) -> Result<teams::DefaultTeamChoice, teams::TeamError> {
        teams::set_default_team(&self.store, principal, raw_team_slug).await
    }

    /// team-membership `GET /team/{slug}/members` — delegates to
    /// [`teams::team_members`].
    pub async fn team_members(
        &self,
        principal: &Principal,
        team_slug: &str,
    ) -> Result<teams::TeamMembersView, teams::TeamError> {
        teams::team_members(&self.store, principal, team_slug).await
    }

    /// team-lifecycle `POST /teams` — delegates to [`teams::create_team`].
    pub async fn create_team(
        &self,
        principal: &Principal,
        raw_name: &str,
    ) -> Result<teams::CreatedTeam, teams::CreateTeamError> {
        teams::create_team(&self.store, principal, raw_name).await
    }

    /// team-lifecycle `POST /team/{slug}/rename` — delegates to
    /// [`teams::rename_team`].
    pub async fn rename_team(
        &self,
        principal: &Principal,
        team_slug: &str,
        raw_name: &str,
    ) -> Result<teams::TeamRenaming, teams::RenameTeamError> {
        teams::rename_team(&self.store, principal, team_slug, raw_name).await
    }

    /// team-lifecycle `GET /team/{slug}/delete` — delegates to
    /// [`teams::delete_preview`].
    pub async fn team_delete_preview(
        &self,
        principal: &Principal,
        team_slug: &str,
    ) -> Result<teams::TeamDeletePreview, teams::TeamError> {
        teams::delete_preview(&self.store, principal, team_slug).await
    }

    /// team-lifecycle `POST /team/{slug}/delete` — delegates to
    /// [`teams::delete_team`].
    pub async fn delete_team(
        &self,
        principal: &Principal,
        team_slug: &str,
    ) -> Result<teams::TeamDeletion, teams::TeamError> {
        teams::delete_team(&self.store, principal, team_slug).await
    }

    /// team-membership `POST /team/{slug}/members` — delegates to
    /// [`teams::add_member`].
    pub async fn add_member_to_team(
        &self,
        principal: &Principal,
        team_slug: &str,
        raw_user_id: &str,
    ) -> Result<teams::AddedMember, teams::TeamError> {
        teams::add_member(&self.store, principal, team_slug, raw_user_id).await
    }

    /// team-membership `POST /team/{slug}/members/{user_id}/role` — delegates to
    /// [`teams::change_role`].
    pub async fn change_member_role(
        &self,
        principal: &Principal,
        team_slug: &str,
        raw_user_id: &str,
        raw_role: &str,
    ) -> Result<teams::RoleChange, teams::TeamError> {
        teams::change_role(&self.store, principal, team_slug, raw_user_id, raw_role).await
    }

    /// team-membership `POST /team/{slug}/members/{user_id}/remove` — delegates
    /// to [`teams::remove_member`].
    pub async fn remove_member_from_team(
        &self,
        principal: &Principal,
        team_slug: &str,
        raw_user_id: &str,
    ) -> Result<teams::MemberRemoval, teams::TeamError> {
        teams::remove_member(&self.store, principal, team_slug, raw_user_id).await
    }

    /// project-lifecycle `POST /team/{t}/project/{p}/rename` — delegates to
    /// [`projects::rename_team_project`].
    pub async fn rename_team_project(
        &self,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
        raw_name: &str,
    ) -> Result<projects::TeamProjectRenaming, projects::RenameProjectError> {
        projects::rename_team_project(&self.store, principal, team_slug, project_slug, raw_name)
            .await
    }

    /// project-lifecycle `GET /team/{t}/project/{p}/delete` — delegates to
    /// [`projects::delete_preview`].
    pub async fn project_delete_preview(
        &self,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
    ) -> Result<projects::ProjectDeletePreview, projects::ProjectLifecycleError> {
        projects::delete_preview(&self.store, principal, team_slug, project_slug).await
    }

    /// project-lifecycle `POST /team/{t}/project/{p}/delete` — delegates to
    /// [`projects::delete_project`].
    pub async fn delete_project(
        &self,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
    ) -> Result<projects::ProjectDeletion, projects::ProjectLifecycleError> {
        projects::delete_project(&self.store, principal, team_slug, project_slug).await
    }

    /// project-lifecycle `foundry doctor list-deleted-projects` — delegates to
    /// [`projects::list_deleted_projects`].
    pub async fn list_deleted_projects(
        &self,
    ) -> Result<Vec<foundry_store::DeletedProjectRow>, foundry_store::StoreError> {
        projects::list_deleted_projects(&self.store).await
    }

    /// project-lifecycle `foundry doctor restore-project <uuid>` — delegates to
    /// [`projects::restore_project`].
    pub async fn restore_project(
        &self,
        project_id: uuid::Uuid,
    ) -> Result<foundry_store::ProjectRestoreOutcome, foundry_store::StoreError> {
        projects::restore_project(&self.store, project_id).await
    }

    /// external-integration-plugins — admins only, else
    /// [`integrations::IntegrationError::NotFound`].
    pub async fn require_workspace_admin(
        &self,
        principal: &Principal,
    ) -> Result<(), integrations::IntegrationError> {
        integrations::require_admin(&*self.store, principal).await
    }

    /// external-integration-plugins — the member's Project emails section.
    pub async fn project_emails(
        &self,
        user_id: uuid::Uuid,
    ) -> Result<integrations::ProjectEmails, integrations::IntegrationError> {
        integrations::project_emails(&*self.store, user_id).await
    }

    /// external-integration-plugins — save the member's project email
    /// choices; a choice for a project they cannot open refuses the save.
    pub async fn save_project_emails(
        &self,
        user_id: uuid::Uuid,
        choices: &[integrations::EmailChoiceInput],
    ) -> Result<Vec<integrations::SavedEmailChoice>, integrations::IntegrationError> {
        integrations::save_project_emails(&*self.store, user_id, choices).await
    }

    /// external-integration-plugins US-EIP-11 — what a stop link's confirm
    /// page names; it changes nothing.
    pub async fn email_stop_target(
        &self,
        project_id: uuid::Uuid,
        event: &str,
    ) -> Result<integrations::EmailStop, integrations::IntegrationError> {
        integrations::email_stop_target(&*self.store, project_id, event).await
    }

    /// external-integration-plugins US-EIP-11 — stop one of the member's
    /// project email choices from its stop link.
    pub async fn stop_project_email(
        &self,
        user_id: uuid::Uuid,
        project_id: uuid::Uuid,
        event: &str,
    ) -> Result<integrations::EmailStop, integrations::IntegrationError> {
        integrations::stop_project_email(&*self.store, user_id, project_id, event).await
    }

    /// external-integration-plugins — the workspace integrations page.
    pub async fn workspace_integrations(
        &self,
        principal: &Principal,
    ) -> Result<integrations::WorkspaceIntegrations, integrations::IntegrationError> {
        integrations::workspace_view(&*self.store, principal).await
    }

    /// external-integration-plugins — the workspace's Matrix connection, for
    /// an admin's test of it (admins only).
    pub async fn workspace_matrix_connection(
        &self,
        principal: &Principal,
    ) -> Result<Option<foundry_store::integrations::SealedConnection>, integrations::IntegrationError>
    {
        integrations::workspace_matrix_connection(&*self.store, principal).await
    }

    /// discord-integration — the workspace's Discord connection, for an
    /// admin's test of it (admins only).
    pub async fn workspace_discord_connection(
        &self,
        principal: &Principal,
    ) -> Result<Option<foundry_store::integrations::SealedConnection>, integrations::IntegrationError>
    {
        integrations::workspace_discord_connection(&*self.store, principal).await
    }

    /// external-integration-plugins — the row a new Slack credential is sealed for.
    pub async fn slack_connection_id(
        &self,
        principal: &Principal,
    ) -> Result<uuid::Uuid, integrations::IntegrationError> {
        integrations::slack_connection_id(&*self.store, principal).await
    }

    /// external-integration-plugins — save a completed Slack install.
    pub async fn connect_slack(
        &self,
        principal: &Principal,
        install: integrations::SlackInstall,
        connection_id: uuid::Uuid,
        sealed: foundry_auth::secret_box::SealedSecret,
        sealed_under: Option<String>,
        now: time::OffsetDateTime,
    ) -> Result<foundry_store::integrations::ConnectionWriteOutcome, integrations::IntegrationError>
    {
        integrations::connect_slack(
            &*self.store,
            principal,
            install,
            connection_id,
            sealed,
            sealed_under,
            now,
        )
        .await
    }

    /// external-integration-plugins — the row a new Matrix bot token is sealed for.
    pub async fn matrix_connection_id(
        &self,
        principal: &Principal,
    ) -> Result<uuid::Uuid, integrations::IntegrationError> {
        integrations::matrix_connection_id(&*self.store, principal).await
    }

    /// external-integration-plugins — save a Matrix bot token the homeserver accepted.
    pub async fn connect_matrix(
        &self,
        principal: &Principal,
        login: integrations::MatrixLogin,
        connection_id: uuid::Uuid,
        sealed: foundry_auth::secret_box::SealedSecret,
        sealed_under: Option<String>,
        now: time::OffsetDateTime,
    ) -> Result<foundry_store::integrations::ConnectionWriteOutcome, integrations::IntegrationError>
    {
        integrations::connect_matrix(
            &*self.store,
            principal,
            login,
            connection_id,
            sealed,
            sealed_under,
            now,
        )
        .await
    }

    /// discord-integration — the row a new Discord bot token is sealed for.
    pub async fn discord_connection_id(
        &self,
        principal: &Principal,
    ) -> Result<uuid::Uuid, integrations::IntegrationError> {
        integrations::discord_connection_id(&*self.store, principal).await
    }

    /// discord-integration — save a Discord bot token Discord accepted, for a
    /// server the bot is in (ADR-EIP-008 d2).
    pub async fn connect_discord(
        &self,
        principal: &Principal,
        login: integrations::DiscordLogin,
        connection_id: uuid::Uuid,
        sealed: foundry_auth::secret_box::SealedSecret,
        sealed_under: Option<String>,
        now: time::OffsetDateTime,
    ) -> Result<foundry_store::integrations::ConnectionWriteOutcome, integrations::IntegrationError>
    {
        integrations::connect_discord(
            &*self.store,
            principal,
            login,
            connection_id,
            sealed,
            sealed_under,
            now,
        )
        .await
    }

    /// external-integration-plugins — what disconnecting the workspace's
    /// connection of `kind` (Slack or Matrix) stops (admins).
    pub async fn disconnect_preview(
        &self,
        principal: &Principal,
        kind: &str,
    ) -> Result<
        Option<foundry_store::integrations::DisconnectPreview>,
        integrations::IntegrationError,
    > {
        integrations::disconnect_preview(&*self.store, principal, kind).await
    }

    /// external-integration-plugins — disconnect the workspace's connection
    /// of `kind` (admins): its credential forgotten, what its routes waited
    /// to send skipped, audited.
    pub async fn disconnect(
        &self,
        principal: &Principal,
        kind: &str,
        now: time::OffsetDateTime,
    ) -> Result<foundry_store::integrations::DisconnectOutcome, integrations::IntegrationError>
    {
        integrations::disconnect(&*self.store, principal, kind, now).await
    }

    /// external-integration-plugins — whether another route of the
    /// workspace still sends to `destination_ref` on its `kind` connection.
    pub async fn room_still_routed(
        &self,
        principal: &Principal,
        kind: &str,
        destination_ref: &str,
    ) -> Result<bool, integrations::IntegrationError> {
        integrations::room_still_routed(&*self.store, principal, kind, destination_ref).await
    }

    /// external-integration-plugins — a project's integrations page.
    pub async fn project_integrations(
        &self,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
    ) -> Result<integrations::ProjectIntegrations, integrations::IntegrationError> {
        integrations::project_view(&*self.store, principal, team_slug, project_slug).await
    }

    /// external-integration-plugins — what a route door acts on (Manage).
    pub async fn route_target(
        &self,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
    ) -> Result<integrations::RouteTarget, integrations::IntegrationError> {
        integrations::route_target(&*self.store, principal, team_slug, project_slug).await
    }

    /// external-integration-plugins — what the route form's preview renders
    /// (Manage; DDR-25: reads only).
    pub async fn route_preview(
        &self,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
    ) -> Result<integrations::RoutePreview, integrations::IntegrationError> {
        integrations::route_preview(&*self.store, principal, team_slug, project_slug).await
    }

    /// external-integration-plugins — a route's delivery history (Manage).
    pub async fn route_history(
        &self,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
        route_id: uuid::Uuid,
    ) -> Result<integrations::RouteHistory, integrations::IntegrationError> {
        integrations::route_history(&*self.store, principal, team_slug, project_slug, route_id)
            .await
    }

    /// Which of the workspace's saved connections `catalogs` cannot read
    /// (admins only; DD-2, judged per connection).
    pub async fn unreadable_connections(
        &self,
        principal: &Principal,
        catalogs: &dyn integrations::DestinationCatalogs,
    ) -> Result<integrations::UnreadableConnections, integrations::IntegrationError> {
        integrations::unreadable_connections(&*self.store, principal, catalogs).await
    }

    /// external-integration-plugins — save a checked Slack route (Manage).
    pub async fn create_route(
        &self,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
        draft: integrations::RouteDraft,
        now: time::OffsetDateTime,
    ) -> Result<uuid::Uuid, integrations::IntegrationError> {
        integrations::create_route(&*self.store, principal, team_slug, project_slug, draft, now)
            .await
    }

    /// The project's route as its edit form and delete dialog show it
    /// (Manage only), else [`integrations::IntegrationError::NotFound`].
    pub async fn managed_route(
        &self,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
        route_id: uuid::Uuid,
    ) -> Result<integrations::ManagedRoute, integrations::IntegrationError> {
        integrations::managed_route(&*self.store, principal, team_slug, project_slug, route_id)
            .await
    }

    /// Pause, resume, edit or delete the project's route (Manage only), with
    /// its audit record; what is already so changes nothing. A route a vendor
    /// refusal stopped resumes only once the vendor shows its destination
    /// usable again. Nothing changes on a connection `catalogs` cannot read
    /// ([`integrations::IntegrationError::Unavailable`], DD-2).
    #[allow(clippy::too_many_arguments)]
    pub async fn change_route(
        &self,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
        route_id: uuid::Uuid,
        action: integrations::RouteAction,
        catalogs: &dyn integrations::DestinationCatalogs,
        now: time::OffsetDateTime,
    ) -> Result<foundry_store::integrations::RouteChangeOutcome, integrations::IntegrationError>
    {
        integrations::change_route(
            &*self.store,
            catalogs,
            principal,
            team_slug,
            project_slug,
            route_id,
            action,
            now,
        )
        .await
    }

    /// multi-workspace-provisioning (US-MWT07, ADR-002/003) — provision a NEW
    /// isolated workspace + its first admin, gated by the INSTANCE super-admin
    /// authority. Delegates to [`provisioning::provision_workspace`].
    pub async fn provision_workspace(
        &self,
        request: provisioning::ProvisionRequest<'_>,
    ) -> Result<provisioning::Provisioned, ServiceError> {
        provisioning::provision_workspace(&self.store, request).await
    }
}

/// multi-workspace-provisioning use-case (US-MWT07, ADR-002/003).
///
/// The operator-CLI driving port (`foundry doctor provision-workspace`) calls
/// this; it is the single trusted place the `is_instance_admin` authz gate and
/// the atomic provision transaction are composed. Kept inline in this crate's
/// orchestration seam (alongside the `board` use-case) rather than a sibling
/// module — it is one fail-closed gate + one delegating call, with the same
/// `Store`-typed surface the seam already owns.
pub mod provisioning {
    use super::{ServiceError, Store};
    use foundry_core::WorkspaceName;
    use secrecy::SecretString;

    /// What the operator asks for: a NEW workspace `name` with a first admin at
    /// `admin_email`, provisioned by the super-admin identified by
    /// `acting_user_id` (already resolved from `--as`/the bootstrap claim).
    /// The name is a [`WorkspaceName`]: every driving adapter applies the one
    /// rule before it can build a request, so this use-case never re-checks it
    /// (instance-workspace-name-rule DDD-5).
    pub struct ProvisionRequest<'a> {
        pub acting_user_id: uuid::Uuid,
        pub workspace_name: WorkspaceName,
        pub admin_email: &'a str,
        /// Initial credential the operator sets for the first admin. The first
        /// admin can reset it by accepting the emitted invite link.
        pub admin_password: SecretString,
        /// When the emitted first-admin invite expires.
        pub invite_expires_at: time::OffsetDateTime,
    }

    /// The observable outcome the CLI reports: the new workspace identity + the
    /// invite row to sign into the first-admin invite link.
    pub struct Provisioned {
        pub workspace_id: uuid::Uuid,
        pub admin_user_id: uuid::Uuid,
        /// The first-admin invite, or `None` when the email already had an
        /// account: that user signs in with it and gets no invite, since
        /// accepting one would set their password.
        pub invite_id: Option<uuid::Uuid>,
        pub invite_expires_at: time::OffsetDateTime,
    }

    /// Provision a new isolated workspace + first admin, FAIL-CLOSED on the
    /// instance super-admin gate.
    ///
    /// - `acting_user_id` is NOT a super-admin ⇒ [`ServiceError::Forbidden`]
    ///   (the CLI maps this to a "not authorized" exit; the refusal is
    ///   observationally independent of whether the target already exists).
    /// - otherwise the workspace + admin + invite commit atomically (the store
    ///   transaction mirrors `create_initial_workspace`). An email that already
    ///   has an account makes that account the first admin, with no invite.
    pub async fn provision_workspace(
        store: &Store,
        request: ProvisionRequest<'_>,
    ) -> Result<Provisioned, ServiceError> {
        let is_admin = store
            .is_instance_admin(request.acting_user_id)
            .await
            .map_err(|_| ServiceError::Internal)?;
        if !is_admin {
            return Err(ServiceError::Forbidden);
        }

        let admin_email_lower = request.admin_email.to_ascii_lowercase();
        let password_hash = foundry_auth::hash_password(&request.admin_password)
            .await
            .map_err(|_| ServiceError::Internal)?;

        let workspace_id = uuid::Uuid::now_v7();
        let admin_user_id = uuid::Uuid::now_v7();
        let invite_id = uuid::Uuid::now_v7();

        let first_admin = store
            .provision_workspace(
                workspace_id,
                request.workspace_name.as_str(),
                admin_user_id,
                &admin_email_lower,
                request.admin_email,
                "Workspace Admin",
                &password_hash,
                invite_id,
                request.invite_expires_at,
            )
            .await
            .map_err(|_| ServiceError::Internal)?;

        let (admin_user_id, invite_id) = match first_admin {
            foundry_store::ProvisionedFirstAdmin::NewUser => (admin_user_id, Some(invite_id)),
            foundry_store::ProvisionedFirstAdmin::ExistingUser { user_id } => (user_id, None),
        };
        Ok(Provisioned {
            workspace_id,
            admin_user_id,
            invite_id,
            invite_expires_at: request.invite_expires_at,
        })
    }
}

/// The authenticated actor a use-case acts on behalf of. Per architecture.md
/// the service cannot tell whether the caller is a human (browser session) or
/// a machine (bearer credential): both carry a `user_id` + `workspace_id`, and
/// authorization is computed from those exactly as today.
#[derive(Debug, Clone)]
pub enum Principal {
    Human {
        user_id: uuid::Uuid,
        workspace_id: uuid::Uuid,
    },
    Machine {
        user_id: uuid::Uuid,
        workspace_id: uuid::Uuid,
        jti: uuid::Uuid,
        /// Team-narrowing filter; `None` = workspace-wide (still bounded by the
        /// bound principal's membership). Checked in the token-auth extractor.
        scope_team_id: Option<uuid::Uuid>,
    },
}

impl Principal {
    /// The acting user's id — the same value whether the caller is a browser
    /// session (Human) or a bearer credential (Machine). Authorization is
    /// computed from this exactly as the HTML handler does today.
    pub fn user_id(&self) -> uuid::Uuid {
        match self {
            Principal::Human { user_id, .. } | Principal::Machine { user_id, .. } => *user_id,
        }
    }

    /// The workspace the actor is bound to.
    pub fn workspace_id(&self) -> uuid::Uuid {
        match self {
            Principal::Human { workspace_id, .. } | Principal::Machine { workspace_id, .. } => {
                *workspace_id
            }
        }
    }

    /// Whether the credential's scope admits `team_id`. A human and a
    /// workspace-wide machine token admit every team (membership is checked
    /// separately); a team-scoped token admits only its own team. Callers
    /// answer a refusal `NotFound`, the same as a team that never existed.
    pub fn reaches_team(&self, team_id: uuid::Uuid) -> bool {
        match self {
            Principal::Machine {
                scope_team_id: Some(scoped_team),
                ..
            } => *scoped_team == team_id,
            _ => true,
        }
    }
}

/// The single source of truth for use-case failures (DESIGN
/// `error-and-observability.md`). foundry-api maps each variant to one HTTP
/// status + JSON envelope code; foundry-app (Feature B) maps the SAME variant
/// to an HTML fragment — the error-side proof of rule-parity.
#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error("not found")]
    NotFound,
    #[error("forbidden")]
    Forbidden,
    #[error("unauthorized")]
    Unauthorized,
    #[error("validation: {code}: {message}")]
    Validation { code: String, message: String },
    #[error("gone")]
    Gone,
    #[error("conflict")]
    Conflict,
    #[error("internal error")]
    Internal,
}

/// A board issue as the neutral core returns it — never HTML, never JSON.
/// foundry-app renders it; foundry-api serializes it.
#[derive(Debug, Clone)]
pub struct BoardIssue {
    pub key: String,
    pub number: i32,
    pub title: String,
    /// Canonical lower_snake state (`backlog`, `todo`, `in_progress`, `done`,
    /// `cancelled`) — the same value the store persists.
    pub state: String,
}

/// One board lane as the neutral core returns it — never HTML, never JSON
/// (board-lane-management, component-boundaries.md §3). `slug` is immutable
/// identity (the value `issues.state` carries), `label` the display value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardLane {
    pub slug: String,
    pub label: String,
}

/// The ONE store-row → neutral-lane mapping every lane read shares
/// (`board::board_view`, `issues::edit_issue_form`, `lanes::list_lanes`).
impl From<foundry_store::LaneRow> for BoardLane {
    fn from(lane: foundry_store::LaneRow) -> Self {
        BoardLane {
            slug: lane.slug,
            label: lane.label,
        }
    }
}

/// The HTML board read's view: the project's lanes in board order plus the
/// same issue rows [`board::list_board_issues`] returns.
#[derive(Debug, Clone)]
pub struct BoardView {
    pub lanes: Vec<BoardLane>,
    pub issues: Vec<BoardIssue>,
}

/// The freshly-created issue a write use-case returns.
#[derive(Debug, Clone)]
pub struct CreatedIssue {
    pub key: String,
    pub number: i32,
    /// The TRIMMED title actually persisted (NFR-WEB-API-CON-02). The create
    /// response must echo this — not the raw request title — so the returned
    /// representation equals what a subsequent read returns.
    pub title: String,
    pub state: String,
}

/// US-W05b machine-token authentication helper. Lives in `foundry-services`
/// (NOT `foundry-api`) so the `/api/v1` adapter never depends on
/// `foundry-store` directly — staying ahead of the Phase-04 boundary guard
/// (`foundry-api ⊀ foundry-store`, architecture.md / step-skeletons option B).
/// The bearer extractor authenticates the JWT crypto itself (verifier in
/// foundry-api), then routes the `jti` denylist read through here.
pub mod auth {
    use super::*;
    use foundry_store::Store;

    /// The principal binding recovered from an ACTIVE machine-token registry
    /// row. The extractor turns this into `Principal::Machine`.
    #[derive(Debug, Clone)]
    pub struct ActiveMachineToken {
        pub user_id: uuid::Uuid,
        pub workspace_id: uuid::Uuid,
        pub scope_team_id: Option<uuid::Uuid>,
    }

    /// The single allowed `foundry-store` touch for the JSON adapter: the
    /// per-request `jti` denylist read. A credential is ACTIVE iff a registry
    /// row exists, is not revoked (`revoked_at IS NULL`), and has not expired
    /// (`expires_at > now`). Every refusal collapses to
    /// `ServiceError::Unauthorized` — the caller is NEVER told which condition
    /// failed (non-enumerable refusal, error-and-observability.md). A store
    /// error also fails closed as `Unauthorized` (no credential is honored when
    /// the denylist cannot be consulted).
    pub async fn resolve_active_token(
        store: &Store,
        jti: uuid::Uuid,
        now: time::OffsetDateTime,
    ) -> Result<ActiveMachineToken, ServiceError> {
        let row = store
            .find_machine_token_by_jti(jti)
            .await
            .map_err(|_| ServiceError::Unauthorized)?
            .ok_or(ServiceError::Unauthorized)?;
        if row.revoked_at.is_some() {
            return Err(ServiceError::Unauthorized);
        }
        if row.expires_at <= now {
            return Err(ServiceError::Unauthorized);
        }
        // Best-effort operational visibility ("when was this credential last
        // seen"). Fire-and-forget — a touch failure NEVER fails the request.
        let _ = store.touch_machine_token_last_used(jti).await;
        Ok(ActiveMachineToken {
            user_id: row.user_id,
            workspace_id: row.workspace_id,
            scope_team_id: row.scope_team_id,
        })
    }
}

pub mod board {
    use super::*;
    use foundry_store::Store;

    /// Board read for the HTML adapter (board-lane-management): ONE
    /// `resolve_member_project`-style gate ([`resolve_board_project`], shared
    /// with [`list_board_issues`]), then the project's lanes (board order,
    /// `Store::list_project_lanes`) + the same issue rows
    /// [`list_board_issues`] returns. `list_board_issues` itself is unchanged
    /// (the JSON list endpoint keeps it). `build_board_page` consumes
    /// `BoardView.lanes`; the `DEFAULT_COLUMNS` const dies in 01-02 (D8).
    pub async fn board_view(
        store: &Store,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
    ) -> Result<BoardView, ServiceError> {
        let (project, key_prefix) =
            resolve_board_project(store, principal, team_slug, project_slug).await?;

        // Empty = project no longer live → the uniform NotFound (INV-PL-3).
        let lanes = store
            .list_project_lanes(project.id)
            .await
            .map_err(|_| ServiceError::Internal)?;
        if lanes.is_empty() {
            return Err(ServiceError::NotFound);
        }
        let lanes = lanes.into_iter().map(BoardLane::from).collect();

        let issues = fetch_board_issues(store, project.id, &key_prefix).await?;

        Ok(BoardView { lanes, issues })
    }

    /// US-W05a / Feature B board read. The SAME function the JSON board
    /// endpoint and (Feature B) the HTML board call — the literal proof of
    /// core neutrality (NFR-WEB-BND-05).
    ///
    /// Takes `&Store`, the `Principal`, and the team/project slugs; performs
    /// the membership authz (`Store::is_team_member`) THEN
    /// `Store::list_issues_by_project`; returns the neutral list (no HTML,
    /// no JSON).
    pub async fn list_board_issues(
        store: &Store,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
    ) -> Result<Vec<BoardIssue>, ServiceError> {
        let (project, key_prefix) =
            resolve_board_project(store, principal, team_slug, project_slug).await?;
        fetch_board_issues(store, project.id, &key_prefix).await
    }

    /// THE board-read authz gate, shared by [`list_board_issues`] and
    /// [`board_view`] so lanes and issues sit behind ONE
    /// `resolve_member_project`-style resolution (board-lane-management,
    /// component-boundaries.md §3).
    async fn resolve_board_project(
        store: &Store,
        principal: &Principal,
        team_slug: &str,
        project_slug: &str,
    ) -> Result<(foundry_store::ProjectRow, foundry_core::ProjectKey), ServiceError> {
        let team = store
            .find_team_by_slug(principal.workspace_id(), team_slug)
            .await
            .map_err(|_| ServiceError::Internal)?
            .ok_or(ServiceError::NotFound)?;

        // Scope narrowing (NFR-WEB-API-SEC-02): a machine credential scoped to
        // a specific team can NEVER reach beyond it, even where the bound
        // principal is a member of other teams. The scope lives in the SIGNED
        // claim, so it cannot be tampered with in transit. A scoped token
        // requesting a different team is refused `NotFound` — the same answer
        // as a team that never existed, so the refusal confirms nothing
        // (uniform 404, 2026-10-15).
        if !principal.reaches_team(team.id) {
            return Err(ServiceError::NotFound);
        }

        // Membership authz BEFORE any fetch — a non-member never sees the
        // board's issues (NFR: refuse without leaking data), and is answered
        // exactly as an unknown team is.
        let is_member = store
            .is_team_member(team.id, principal.user_id())
            .await
            .map_err(|_| ServiceError::Internal)?;
        if !is_member {
            return Err(ServiceError::NotFound);
        }

        let project = store
            .find_project_by_slug(team.id, project_slug)
            .await
            .map_err(|_| ServiceError::Internal)?
            .ok_or(ServiceError::NotFound)?;

        let key_prefix = foundry_core::ProjectKey::try_new(&project.key_prefix)
            .map_err(|_| ServiceError::Internal)?;

        Ok((project, key_prefix))
    }

    /// The neutral issue rows for a resolved project — the SAME mapping both
    /// board reads return.
    async fn fetch_board_issues(
        store: &Store,
        project_id: uuid::Uuid,
        key_prefix: &foundry_core::ProjectKey,
    ) -> Result<Vec<BoardIssue>, ServiceError> {
        let rows = store
            .list_issues_by_project(project_id)
            .await
            .map_err(|_| ServiceError::Internal)?;

        Ok(rows
            .into_iter()
            .map(|row| BoardIssue {
                key: issue_key(key_prefix, row.number),
                number: row.number,
                title: row.title,
                state: row.state,
            })
            .collect())
    }

    /// Render the canonical `{PREFIX}-{N}` issue key, matching the format the
    /// HTML board produces via `foundry_core::IssueKey`. Falls back to a manual
    /// format only if the (allocator-guaranteed `>= 1`) number is ever invalid,
    /// so a bad row can never panic the read path.
    fn issue_key(key_prefix: &foundry_core::ProjectKey, number: i32) -> String {
        match u32::try_from(number)
            .ok()
            .and_then(|n| foundry_core::IssueKey::try_new(key_prefix, n).ok())
        {
            Some(key) => key.to_string(),
            None => format!("{}-{}", key_prefix.as_str(), number),
        }
    }
}

pub mod comments;
pub mod integrations;
pub mod issues;
pub mod lanes;
pub mod projects;
pub mod teams;
pub mod tokens;
pub mod workspaces;

#[cfg(test)]
mod principal_reaches_team {
    use super::Principal;
    use uuid::Uuid;

    fn machine(scope_team_id: Option<Uuid>) -> Principal {
        Principal::Machine {
            user_id: Uuid::new_v4(),
            workspace_id: Uuid::new_v4(),
            jti: Uuid::new_v4(),
            scope_team_id,
        }
    }

    #[test]
    fn a_team_scoped_token_reaches_only_its_own_team() {
        let own = Uuid::new_v4();
        let principal = machine(Some(own));
        assert!(principal.reaches_team(own));
        assert!(!principal.reaches_team(Uuid::new_v4()));
    }

    #[test]
    fn a_workspace_wide_token_and_a_human_reach_every_team() {
        let human = Principal::Human {
            user_id: Uuid::new_v4(),
            workspace_id: Uuid::new_v4(),
        };
        assert!(machine(None).reaches_team(Uuid::new_v4()));
        assert!(human.reaches_team(Uuid::new_v4()));
    }
}
