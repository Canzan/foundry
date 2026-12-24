//! The instance integrations page's own state: every line, offer and way out
//! the page shows, and nothing the page is judged from. `page_state` in
//! [`super::instance`] decides it; this file holds only what it is.

use super::instance::{SavedSlackLines, SlackOffer, SlackSetup, StartOverWay, SAVE_SLACK_APP};
use super::secrets_key::KeyOffer;

/// What the page shows and offers. Never a key, a key id or a secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageState {
    /// I-25, or I-27 / I-31 in its place; none when no key file was made
    /// (`Withheld`): the mode's own line says what is wrong.
    pub instance_key: Option<String>,
    /// I-2, I-2e, I-2e0, I-3, I-4 or I-26; none without an instance key.
    pub secrets_key: Option<&'static str>,
    /// The one sentence appended to the I-26 restore words while another live
    /// Foundry server still opens the stored key, which it never rewrites
    /// (US-IIS-07 AC 2).
    pub secrets_key_appended: Option<&'static str>,
    pub offer: Option<KeyOffer>,
    /// The way out of a stored secrets key this Foundry cannot open
    /// (US-IIS-07 AC 2, I-26): where she reads what starting over discards
    /// before anything is discarded. Never beside `offer`'s Replace: the two
    /// belong to different states of the stored key (L7).
    pub start_over: Option<StartOverWay>,
    /// I-8 or I-9.
    pub matrix: &'static str,
    /// Discord's I-8 or I-9: the kind seals a bot token for each workspace,
    /// so it is ready exactly where Matrix is (ADR-EIP-008 d2).
    pub discord: &'static str,
    /// I-5: with a secrets key and no Slack app.
    pub slack: Option<SlackSetup>,
    /// I-6: the saved app in effect.
    pub saved_slack: Option<SavedSlackLines>,
    /// I-13: a saved app this Foundry cannot read.
    pub saved_unreadable: Option<&'static str>,
    /// I-7: the environment's app in effect.
    pub environment_slack: Option<String>,
    /// The Slack app form: wherever credentials seal - under I-5, I-7, I-13
    /// and beside I-6, where it is the replace form (US-IIS-05 AC 1).
    pub slack_form: bool,
    /// The client ID of the app in effect (I-6, I-7), which the form offers.
    pub current_client_id: Option<String>,
    /// The controls the page offers over the app in effect (US-IIS-05):
    /// Replace, which the Slack app form's own control carries, and Remove,
    /// which opens the door that reads I-15 first.
    pub slack_offers: Vec<SlackOffer>,
}

impl PageState {
    /// Whether the page offers `offer` over the app in effect.
    pub fn offers(&self, offer: SlackOffer) -> bool {
        self.slack_offers.contains(&offer)
    }

    /// The Slack app form's own control: over the app saved here it is the
    /// Replace control (US-IIS-05 AC 1); anywhere else the form enters an
    /// app for the first time.
    pub fn slack_form_control(&self) -> &'static str {
        match self.offers(SlackOffer::Replace) {
            true => SlackOffer::Replace.label(),
            false => SAVE_SLACK_APP,
        }
    }

    /// The client ID the Slack app form holds: what a refused save typed
    /// (I-11, I-12), else the client ID of the app in effect, so a rotation
    /// of its secrets needs no retyping (US-IIS-05 AC 1).
    pub fn form_client_id<'page>(&'page self, typed: &'page str) -> &'page str {
        if typed.is_empty() {
            self.current_client_id.as_deref().unwrap_or_default()
        } else {
            typed
        }
    }
}
