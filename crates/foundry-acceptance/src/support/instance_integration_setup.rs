//! instance-integration-setup driver (`tests/features/instance-integration-setup.feature`,
//! Deliverable A: US-IIS-01, 02, 03, 06, 08; Deliverable B: US-IIS-04's
//! wayfinding and US-IIS-05's replace - the saved app's own secrets rotated
//! and another app entered whole).
//!
//! Extends, not duplicates, the external-integration-plugins driver: the
//! Background, people, sessions, the in-process settings seam (`rewire`), the
//! operator's process, the replicas and the Slack double all come from
//! `support::external_integration_plugins`. This module owns:
//!
//! - **The vocabulary** (Mandate 12, criterion 1): [`KeySetting`],
//!   [`Restart`], [`InstanceDoor`], [`Button`], [`Offer`], [`Signer`],
//!   [`BadStart`], [`Refusal`], [`IisState`].
//! - **The doors** DESIGN pinned for Deliverable A (brief.md "For Acceptance
//!   Designer"): `GET /admin/instance/integrations`, `POST …/secrets-key`,
//!   `POST …/secrets-key/move`, `POST …/slack`; observed through the shipped
//!   `/workspace/integrations`, the route form, `/integrations/slack/events`,
//!   `/workspace/integrations/slack/install`, the instance dashboard, `/readyz`
//!   and the operator's `/metrics`.
//! - **How the operator configures Foundry**: the instance key
//!   (`FOUNDRY_INSTANCE_KEY`, legacy `FOUNDRY_SECRETS_KEY`), a temp
//!   `FOUNDRY_DATA_DIR` per scenario (never the real `/var/lib/foundry`), a
//!   short `FOUNDRY_INTEGRATIONS_RELOAD_MS`, `FOUNDRY_PUBLIC_URL` set or not,
//!   and a Slack app given as settings. They reach the in-process app through
//!   [`boot`] (`eip::rewire`, which with the restart goes through the one
//!   shared boot function `Integrations::boot`, ADR-IIS-001 decision 9) and
//!   the operator's process through its environment.
//!
//! Every oracle reads what a person or an operator reads: pages, the activity,
//! the key file in the scenario's own directory, `/readyz`, `/metrics`,
//! process output. Two exceptions, both named by DISCUSS and DESIGN: the
//! database-dump attack reads every table (US-IIS-02 AC 3, the dump is the
//! attack surface) and the race counts stored secrets keys (brief.md: "assert
//! one row"). The generated secrets key is read only through the
//! `integrations-test-seam` reader (`secrets_key_seam`, a RED scaffold today).
//!
//! Page seams DISTILL pins (DELIVER may change them together with this file):
//! a button is a `<button>` (or submit input) whose text is the copy, inside
//! the form that posts it; the Slack app form holds inputs `client_id`,
//! `client_secret`, `signing_secret`; the addresses `[data-slack-redirect-url]`
//! and `[data-slack-events-url]`; the manifest `pre[data-slack-manifest]` (as on
//! the shipped setup page); the activity `[data-instance-integration-activity] li`.
//!
//! Scenario names: the scenario's temp data directory reads as
//! `/var/lib/foundry`, and an in-process app's own fallback address as
//! `http://localhost:8080`, through `eip.names` (as Matrix names are mapped).

use crate::steps::handler_instrumentation::FoundrySubprocess;
use crate::support::external_integration_plugins::{
    self as eip, link_hrefs, texts_of, MATRIX_CONNECT, SLACK_EVENTS, SLACK_INSTALL, SLACK_SETUP,
    WORKSPACE_INTEGRATIONS,
};
use crate::support::html_assertions::{parse, select_all};
use crate::support::multi_replica_harness::{MultiReplicaHarness, ReplicaTime};
use crate::support::slack_double::{self as sd, Approval, SlackTeam};
use crate::support::team_membership::{self as tm, Answer};
use crate::world::FoundryWorld;
use base64::Engine as _;
use reqwest::header::COOKIE;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

// ===========================================================================
// Doors and planted values
// ===========================================================================

pub const INSTANCE_INTEGRATIONS: &str = "/admin/instance/integrations";
pub const SECRETS_KEY_DOOR: &str = "/admin/instance/integrations/secrets-key";
pub const MOVE_DOOR: &str = "/admin/instance/integrations/secrets-key/move";
pub const SLACK_APP_DOOR: &str = "/admin/instance/integrations/slack";
/// Where a submission of another app waits while workspaces are connected
/// through the current one (US-IIS-05 AC 2).
pub const SLACK_CONFIRM_DOOR: &str = "/admin/instance/integrations/slack/confirm";
/// Where Priya reads what removing this Foundry's Slack app stops, and
/// removes it (US-IIS-05 AC 3).
pub const SLACK_REMOVE_DOOR: &str = "/admin/instance/integrations/slack/remove";
/// Where Priya reads how many saved credentials a replacement seals again,
/// and confirms it (US-IIS-07 AC 1, I-23 then I-24).
pub const REPLACE_DOOR: &str = "/admin/instance/integrations/secrets-key/replace";
/// Where Priya reads what starting over discards, and what it asks her to
/// type first (US-IIS-07 AC 4, I-28 then I-28a).
pub const START_OVER_DOOR: &str = "/admin/instance/integrations/secrets-key/start-over";
pub const INSTANCE_DASHBOARD: &str = "/admin/instance/workspaces";

/// The operator's instance key (32 bytes, base64url; a planted value).
pub const OPERATOR_KEY: &str = "aWlzLXNlbnRpbmVsLW9wZXJhdG9yLWluc3RhbmNlLTE";
/// A different operator key: another server's, or the one that replaces a file.
pub const OTHER_OPERATOR_KEY: &str = "aWlzLXNlbnRpbmVsLW9wZXJhdG9yLWluc3RhbmNlLTI";
/// The legacy `FOUNDRY_SECRETS_KEY` an instance configured before this feature holds.
pub const LEGACY_KEY: &str = eip::SECRETS_KEY;
/// A 20-character value: decodes to 15 bytes, not 32 (US-IIS-08 example 5).
pub const SHORT_KEY: &str = "c2hvcnQtaWlzLWtleS14";

/// The Slack app of the stories (planted test values, DISCUSS "Scenario cast").
pub const CLIENT_ID: &str = "6123456789012.7234567890123";
pub const CLIENT_SECRET: &str = "3f9c0a7e5b2d4c18a6e0f7b9d2c4e1a8";
pub const SIGNING_SECRET: &str = "b7e1d4c9a2f05e3b8c6d1a7f4e9b2c05";
/// Another app (US-IIS-05's switch target; here saved while the environment's wins).
pub const OTHER_CLIENT_ID: &str = "6123456789012.8888888888888";
pub const OTHER_CLIENT_SECRET: &str = "0a1b2c3d4e5f60718293a4b5c6d7e8f9";
pub const OTHER_SIGNING_SECRET: &str = "9f8e7d6c5b4a39281706f5e4d3c2b1a0";
/// The signing secret Priya pastes after Slack regenerates it for the same
/// app. It is a value this Foundry never held: a rotation to the secret the
/// app already holds is unobservable, so the rotation scenarios cannot use
/// [`SIGNING_SECRET`] as "the new one".
pub const ROTATED_SIGNING_SECRET: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f0";
/// A signing secret Foundry never held (events signed with it are refused).
pub const STRANGER_SIGNING_SECRET: &str = "11111111111111111111111111111111";

pub const PUBLIC_URL: &str = "https://foundry.example.org";
/// How the scenario's temp data directory reads in the Gherkin.
pub const SCENARIO_DATA_DIR: &str = "/var/lib/foundry";
/// How an in-process app's own fallback address reads in the Gherkin.
pub const SCENARIO_FALLBACK_URL: &str = "http://localhost:8080";
/// `FOUNDRY_INTEGRATIONS_RELOAD_MS` in acceptance (brief.md: short, e.g. 200).
pub const RELOAD_MS: u64 = 200;

/// The bound the stories state ("within 60 seconds", D10).
const LIVE_BOUND: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_millis(200);
/// Shared-clock time that passes per poll on the replicas (time is advanced,
/// not slept, brief.md "Time").
const CLOCK_STEP: Duration = Duration::from_secs(1);
const KEY_FILE: &str = "instance.key";
const ACTIVITY: &str = "[data-instance-integration-activity] li";

// ===========================================================================
// Vocabulary
// ===========================================================================

/// How the operator gives Foundry its instance key (the Given "this Foundry
/// starts with …").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeySetting {
    /// `FOUNDRY_INSTANCE_KEY`.
    Operator,
    /// `FOUNDRY_SECRETS_KEY` only: an instance configured before this feature.
    Legacy,
    /// No key setting; a writable data directory (Foundry makes the file).
    FileWritable,
    /// No key setting; the data directory cannot hold a file (I-27).
    FileUnwritable,
    /// No key setting; a key file that cannot be parsed (I-31).
    FileUnreadable,
    /// Both names set to empty values: unset (DEVOPS Constraints).
    BothEmpty,
    /// Both names set to the same key: the legacy name (ADR-IIS-001 r4).
    BothSame,
}

impl KeySetting {
    pub fn parse(words: &str) -> Self {
        match words.trim() {
            "its instance key set by the operator" => Self::Operator,
            "the legacy FOUNDRY_SECRETS_KEY setting" => Self::Legacy,
            "no instance key setting and a writable data directory" => Self::FileWritable,
            "no instance key setting and a data directory it cannot write" => Self::FileUnwritable,
            "no instance key setting and an instance key file it cannot read" => {
                Self::FileUnreadable
            }
            "FOUNDRY_INSTANCE_KEY and FOUNDRY_SECRETS_KEY both set to empty values" => {
                Self::BothEmpty
            }
            "FOUNDRY_INSTANCE_KEY and FOUNDRY_SECRETS_KEY set to the same key" => Self::BothSame,
            other => panic!("unknown key setting {other:?}"),
        }
    }
}

/// What changed when this Foundry restarted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restart {
    Same,
    OtherOperatorKey,
    SameKeyNewName,
    WithoutEnvironmentApp,
    OtherKeyFile,
    /// The key file is there but holds no key this Foundry can read (I-31),
    /// with no operator key set: no instance key is read at all.
    UnreadableKeyFile,
    /// The operator found the backup: the instance key the stored secrets key
    /// was sealed with is set again, which is the restore I-26 asks for.
    KeyItWasSealedWith,
}

impl Restart {
    pub fn parse(words: &str) -> Self {
        match words.trim() {
            "with the same settings" => Self::Same,
            "with a different instance key set by the operator" => Self::OtherOperatorKey,
            "with the same key under FOUNDRY_INSTANCE_KEY" => Self::SameKeyNewName,
            "without the Slack app in its environment" => Self::WithoutEnvironmentApp,
            "with a different instance key file" => Self::OtherKeyFile,
            "with an instance key file it cannot read" => Self::UnreadableKeyFile,
            "with the instance key it was sealed with" => Self::KeyItWasSealedWith,
            other => panic!("unknown restart {other:?}"),
        }
    }
}

/// A write door of the instance page, posted directly (not from the page).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceDoor {
    Generate,
    Move,
    /// The replace of the secrets key itself: it carries nothing but the form
    /// token, so a stale tab and the page's own control post the same thing
    /// (US-IIS-07 AC 1).
    Replace,
    /// The start over of the secrets key: posted with no confirmation typed,
    /// which is what a stale tab and a kept link carry (US-IIS-07 AC 4).
    StartOver,
    SlackSave,
    /// The confirm of a submission waiting behind I-14: it carries nothing but
    /// the form token, so a stale tab, a forged form and the page's own
    /// control all post the same thing.
    SlackConfirm,
    /// The remove of this Foundry's Slack app: it too carries nothing but the
    /// form token (US-IIS-05 AC 3).
    SlackRemove,
}

impl InstanceDoor {
    pub fn parse(words: &str) -> Self {
        match words.trim() {
            "generate" => Self::Generate,
            "move" => Self::Move,
            "replace" => Self::Replace,
            "start over" => Self::StartOver,
            "Slack app save" => Self::SlackSave,
            "Slack confirm" => Self::SlackConfirm,
            "Slack remove" => Self::SlackRemove,
            other => panic!("unknown instance door {other:?}"),
        }
    }

    fn path(self) -> &'static str {
        match self {
            Self::Generate => SECRETS_KEY_DOOR,
            Self::Move => MOVE_DOOR,
            Self::Replace => REPLACE_DOOR,
            Self::StartOver => START_OVER_DOOR,
            Self::SlackSave => SLACK_APP_DOOR,
            Self::SlackConfirm => SLACK_CONFIRM_DOOR,
            Self::SlackRemove => SLACK_REMOVE_DOOR,
        }
    }

    fn fields(self) -> Vec<(String, String)> {
        match self {
            Self::Generate
            | Self::Move
            | Self::Replace
            | Self::StartOver
            | Self::SlackConfirm
            | Self::SlackRemove => Vec::new(),
            Self::SlackSave => slack_fields(CLIENT_ID, CLIENT_SECRET, SIGNING_SECRET),
        }
    }
}

/// A control the instance page offers over the Slack app in effect: Replace
/// enters another app or another secret of the same one, Remove takes Slack
/// off this Foundry (US-IIS-05; withheld under the environment's app,
/// US-IIS-06 AC 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlackControl {
    Replace,
    Remove,
}

impl SlackControl {
    pub fn parse(words: &str) -> Self {
        match words.trim() {
            "Replace" => Self::Replace,
            "Remove" => Self::Remove,
            other => panic!("unknown Slack control {other:?}"),
        }
    }

    /// The words Priya reads on the control.
    pub fn label(self) -> &'static str {
        match self {
            Self::Replace => "Replace",
            Self::Remove => "Remove",
        }
    }
}

/// A button the instance page offers (or withholds), by its copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Generate,
    Move,
    Replace,
    StartOver,
    /// I-14's own control, on the confirm page (US-IIS-05 AC 2).
    SaveNewApp,
    /// I-15's own control, on the remove page (US-IIS-05 AC 3).
    RemoveApp,
}

impl Button {
    pub fn parse(words: &str) -> Self {
        match words.trim() {
            "Generate secrets key" => Self::Generate,
            "Move to a secrets key" => Self::Move,
            "Replace secrets key" => Self::Replace,
            "Start over" => Self::StartOver,
            "Save the new app" => Self::SaveNewApp,
            "Remove" => Self::RemoveApp,
            other => panic!("unknown button {other:?}"),
        }
    }

    /// The way a page offers, as a scenario names it.
    pub fn way(words: &str) -> Self {
        match words.trim() {
            "start over" => Self::StartOver,
            "replace the secrets key" => Self::Replace,
            other => panic!("unknown way {other:?}"),
        }
    }

    pub fn copy(self) -> &'static str {
        match self {
            Self::Generate => "Generate secrets key",
            Self::Move => "Move to a secrets key",
            Self::Replace => "Replace secrets key",
            Self::StartOver => "Start over",
            Self::SaveNewApp => "Save the new app",
            Self::RemoveApp => SlackControl::Remove.label(),
        }
    }
}

/// "offered" | "not offered".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer(pub bool);

impl Offer {
    /// "a" | "no", as a scenario names a way a page offers.
    pub fn of_way(word: &str) -> Self {
        match word.trim() {
            "a" => Self(true),
            "no" => Self(false),
            other => panic!("unknown way offer {other:?}"),
        }
    }

    pub fn parse(word: &str) -> Self {
        match word.trim() {
            "offered" => Self(true),
            "not offered" => Self(false),
            other => panic!("unknown offer {other:?}"),
        }
    }
}

/// What a workspace page offers on every replica.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceOffer {
    ConnectMatrix,
    AddToSlack,
}

impl WorkspaceOffer {
    pub fn parse(words: &str) -> Self {
        match words.trim() {
            "to connect Matrix" => Self::ConnectMatrix,
            "Add to Slack" => Self::AddToSlack,
            other => panic!("unknown workspace offer {other:?}"),
        }
    }

    fn holds(self, answer: &Answer) -> bool {
        let seen = eip::text(answer);
        match self {
            Self::ConnectMatrix => {
                tm::forms(&answer.body)
                    .iter()
                    .any(|f| f.action.ends_with(MATRIX_CONNECT))
                    && seen.contains("Connect Matrix")
            }
            Self::AddToSlack => {
                hrefs(&answer.body)
                    .iter()
                    .any(|h| h.ends_with(SLACK_INSTALL))
                    && seen.contains("Add to Slack")
            }
        }
    }
}

/// Which secret signs Slack's URL verification challenge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signer {
    Saved,
    /// The secret Slack regenerated and Priya pasted in (US-IIS-05 AC 1).
    Rotated,
    /// The secret that rotation replaced: the same bytes the app was saved
    /// with, now out of effect.
    Replaced,
    Stranger,
}

impl Signer {
    pub fn parse(words: &str) -> Self {
        match words.trim() {
            "the saved signing secret" | "the signing secret the removed app was saved with" => {
                Self::Saved
            }
            "the rotated signing secret" | "the signing secret now in effect" => Self::Rotated,
            "the signing secret it replaced" => Self::Replaced,
            "another signing secret" => Self::Stranger,
            other => panic!("unknown signer {other:?}"),
        }
    }

    fn secret(self) -> &'static str {
        match self {
            Self::Saved | Self::Replaced => SIGNING_SECRET,
            Self::Rotated => ROTATED_SIGNING_SECRET,
            Self::Stranger => STRANGER_SIGNING_SECRET,
        }
    }
}

/// A key setting Foundry must refuse to start with (US-IIS-08 AC 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadStart {
    ShortInstanceKey,
    ConflictingNames,
}

impl BadStart {
    pub fn parse(words: &str) -> Self {
        match words.trim() {
            "an instance key of 20 characters" => Self::ShortInstanceKey,
            "FOUNDRY_INSTANCE_KEY and FOUNDRY_SECRETS_KEY set to different keys" => {
                Self::ConflictingNames
            }
            other => panic!("unknown start setting {other:?}"),
        }
    }
}

/// The settings a refusal names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    InstanceKey,
    BothNames,
}

impl Refusal {
    pub fn parse(words: &str) -> Self {
        match words.trim() {
            "FOUNDRY_INSTANCE_KEY" => Self::InstanceKey,
            "FOUNDRY_INSTANCE_KEY and FOUNDRY_SECRETS_KEY" => Self::BothNames,
            other => panic!("unknown refusal {other:?}"),
        }
    }

    fn names(self) -> &'static [&'static str] {
        match self {
            Self::InstanceKey => &["FOUNDRY_INSTANCE_KEY"],
            Self::BothNames => &["FOUNDRY_INSTANCE_KEY", "FOUNDRY_SECRETS_KEY"],
        }
    }
}

/// The scenario's operator settings and what the steps read back.
#[derive(Default)]
pub struct IisState {
    /// `FOUNDRY_INSTANCE_KEY` (`Some("")`: set to an empty value).
    pub instance_key: Option<String>,
    /// `FOUNDRY_SECRETS_KEY` (the legacy name).
    pub legacy_key: Option<String>,
    /// The scenario's temp directory (dropped with the scenario).
    pub temp: Option<tempfile::TempDir>,
    /// `FOUNDRY_DATA_DIR`.
    pub data_dir: Option<PathBuf>,
    /// The Slack app is given as settings (`SLACK_CLIENT_ID` and the rest).
    pub environment_app: bool,
    /// The operator never set `FOUNDRY_PUBLIC_URL`.
    pub public_url_unset: bool,
    /// The second server of a two-server scenario (the first is `eip.process`).
    pub second: Option<FoundrySubprocess>,
    /// The two answers of the generate race, each followed on its replica.
    pub race: Vec<Answer>,
    /// The whole database as text (the dump attack, the sweep).
    pub dump: Option<String>,
    /// The key file's bytes before the When.
    pub file_before: Option<Vec<u8>>,
    /// The address Priya landed on, query and all: what her own reload asks
    /// for again.
    pub landed: Option<String>,
    /// The secrets key stored before the When (through the key test seam):
    /// what a reading door may not change, and what a replacement must.
    pub key_before: Option<String>,
    /// The instance Activity Priya read before the When, newest first: the
    /// population a "nothing was recorded" oracle is read against.
    pub activity_before: Option<Vec<String>>,
    /// Pages swept for planted values.
    pub swept: Vec<Answer>,
    /// The version every replica follows, read before the When: a reading
    /// door may not bump it, because a bump makes every replica rebuild.
    pub version_before: Option<i64>,
    /// Whether that second server is still running, so a wait for the beats
    /// of this scenario knows how many servers still record one.
    pub other_server_running: bool,
    /// A second Foundry server of this database, reached only at its own
    /// address: Priya keeps reading the server she opened the page on, and
    /// this one is there to beat its own state row (US-IIS-07 AC 4's gate).
    pub other_server: Option<MultiReplicaHarness>,
}

impl std::fmt::Debug for IisState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IisState")
            .field("instance_key", &self.instance_key)
            .field("legacy_key", &self.legacy_key)
            .field("data_dir", &self.data_dir)
            .field("environment_app", &self.environment_app)
            .field("landed", &self.landed)
            .finish_non_exhaustive()
    }
}

// ===========================================================================
// Settings and boot
// ===========================================================================

/// The settings this feature adds, by name.
fn iis_env(world: &FoundryWorld) -> Vec<(&'static str, String)> {
    let s = &world.iis;
    let mut env = vec![("FOUNDRY_INTEGRATIONS_RELOAD_MS", RELOAD_MS.to_string())];
    if let Some(dir) = &s.data_dir {
        env.push(("FOUNDRY_DATA_DIR", dir.display().to_string()));
    }
    if let Some(key) = &s.instance_key {
        env.push(("FOUNDRY_INSTANCE_KEY", key.clone()));
    }
    if let Some(key) = &s.legacy_key {
        env.push(("FOUNDRY_SECRETS_KEY", key.clone()));
    }
    if s.environment_app {
        env.push(("SLACK_CLIENT_ID", CLIENT_ID.to_string()));
        env.push(("SLACK_CLIENT_SECRET", CLIENT_SECRET.to_string()));
        env.push(("SLACK_SIGNING_SECRET", SIGNING_SECRET.to_string()));
    }
    // The Slack test seams (D13) apply to whichever app is in effect.
    if let Some(double) = &world.eip.slack {
        env.push(("SLACK_API_BASE_URL", double.api_base_url()));
        env.push(("SLACK_AUTHORIZE_URL", double.authorize_url()));
    }
    env
}

/// Hand the feature's settings to the eip spec: the eip spec spells no key
/// and no Slack app of its own here, so no name is given twice.
fn apply(world: &mut FoundryWorld) {
    world.eip.spec.secrets_key = None;
    world.eip.spec.previous_secrets_key = None;
    world.eip.spec.slack_app = eip::SlackAppSetup::None;
    world.eip.spec.public_url = if world.iis.public_url_unset {
        None
    } else {
        Some(PUBLIC_URL.to_string())
    };
    world.eip.spec.extra_env = iis_env(world);
    if let Some(dir) = world.iis.data_dir.clone() {
        name(world, SCENARIO_DATA_DIR, &dir.display().to_string());
    }
}

/// Map a real value to the words the scenario uses for it.
fn name(world: &mut FoundryWorld, scenario: &str, real: &str) {
    let map = &mut world.eip.names.map;
    map.retain(|(s, _)| s != scenario);
    map.push((scenario.to_string(), real.to_string()));
}

/// Start (or restart) the in-process Foundry, and every replica, with the
/// scenario's settings, through `eip::rewire` and so the one shared boot
/// function `main.rs` starts with (brief.md "Boot and restart").
pub async fn boot(world: &mut FoundryWorld) {
    apply(world);
    if world.iis.public_url_unset {
        let fallback = match &world.eip.replicas {
            Some(r) => r.base_url(),
            None => tm::harness(world).base_url(),
        };
        name(world, SCENARIO_FALLBACK_URL, &fallback);
    }
    eip::rewire(world).await;
}

async fn ensure_double(world: &mut FoundryWorld) {
    let double = eip::ensure_slack(world).await;
    double.expect_client_secret(CLIENT_SECRET);
}

/// Set the key settings and the scenario's data directory, without starting.
fn configure(world: &mut FoundryWorld, setting: KeySetting) {
    let temp = tempfile::tempdir().expect("the scenario's temp directory");
    let dir = temp.path().to_path_buf();
    world.iis.instance_key = None;
    world.iis.legacy_key = None;
    world.iis.data_dir = Some(dir.clone());
    match setting {
        KeySetting::Operator => world.iis.instance_key = Some(OPERATOR_KEY.into()),
        KeySetting::Legacy => world.iis.legacy_key = Some(LEGACY_KEY.into()),
        KeySetting::FileWritable => {}
        KeySetting::FileUnwritable => {
            // A path under a regular file can never be a directory, whoever
            // runs the test (root included).
            let blocker = dir.join("not-a-directory");
            std::fs::write(&blocker, b"a file, not a directory\n").expect("plant the blocker");
            world.iis.data_dir = Some(blocker);
        }
        KeySetting::FileUnreadable => {
            let file = dir.join(KEY_FILE);
            write_private(&file, b"this is not an instance key\n");
            world.iis.file_before = Some(std::fs::read(&file).expect("the planted file"));
        }
        KeySetting::BothEmpty => {
            world.iis.instance_key = Some(String::new());
            world.iis.legacy_key = Some(String::new());
        }
        KeySetting::BothSame => {
            world.iis.instance_key = Some(OPERATOR_KEY.into());
            world.iis.legacy_key = Some(OPERATOR_KEY.into());
        }
    }
    world.iis.temp = Some(temp);
}

fn write_private(path: &Path, bytes: &[u8]) {
    use std::io::Write as _;
    use std::os::unix::fs::OpenOptionsExt as _;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
    f.write_all(bytes).expect("write the file");
}

/// "<person> is this Foundry's instance admin" (an `instance_admins` row,
/// seeded as people are). Someone who is an instance admin without being a
/// workspace admin is a viewer of her own: she reaches a project's route form
/// as its team's lead, never the workspace integrations page.
pub async fn given_instance_admin(world: &mut FoundryWorld, person: &str) {
    let who = tm::resolve_person(world, person).id;
    sqlx::query("INSERT INTO instance_admins (user_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(who)
        .execute(&tm::pool(world))
        .await
        .unwrap_or_else(|e| panic!("seed {person}'s instance_admins row: {e}"));
}

/// "this Foundry starts with <setting>".
pub async fn given_starts(world: &mut FoundryWorld, setting: KeySetting) {
    ensure_double(world).await;
    configure(world, setting);
    boot(world).await;
}

/// "FOUNDRY_PUBLIC_URL is not set for this Foundry".
pub async fn given_public_url_unset(world: &mut FoundryWorld) {
    world.iis.public_url_unset = true;
    boot(world).await;
}

/// "Foundry's environment sets the Slack app <client id>".
pub async fn given_environment_app(world: &mut FoundryWorld) {
    ensure_double(world).await;
    world.iis.environment_app = true;
    boot(world).await;
}

/// "this Foundry runs as two replicas with <setting>".
pub async fn given_replicas(world: &mut FoundryWorld, setting: KeySetting) {
    ensure_double(world).await;
    configure(world, setting);
    world.eip.spec.in_process_worker = false;
    boot(world).await;
    let now = {
        use foundry_app::Clock as _;
        tm::harness(world).fake_clock.now()
    };
    let replicas = MultiReplicaHarness::spawn_sharing_schema_with_time(
        2,
        tm::harness(world),
        now,
        ReplicaTime::Frozen,
    )
    .await;
    world.eip.replicas = Some(replicas);
    // Each replica starts with the operator's settings.
    boot(world).await;
}

// ---- the operator's process (subprocess lane) ------------------------------

/// "Foundry runs as the operator's standalone process with <setting>": the
/// prebuilt binary on the scenario's schema. The in-process app is never
/// given these settings, so it makes no key file of its own.
pub async fn given_standalone(world: &mut FoundryWorld, setting: KeySetting) {
    ensure_double(world).await;
    configure(world, setting);
    world.eip.spec.in_process_worker = false;
    apply(world);
    eip::start_process(world).await;
}

/// "two Foundry servers share one data directory and neither has an instance
/// key setting": configured, not started.
pub async fn given_two_servers_sharing(world: &mut FoundryWorld) {
    ensure_double(world).await;
    configure(world, KeySetting::FileWritable);
    world.eip.spec.in_process_worker = false;
    apply(world);
}

async fn spawn_server(world: &FoundryWorld, label: &str) -> FoundrySubprocess {
    let (url, schema) = eip::database_url(world).await;
    let mut env = eip::instance_env(world);
    env.push(("FOUNDRY_DB_SCHEMA", schema.clone()));
    let label = if label.is_empty() {
        schema
    } else {
        format!("{schema}_{label}")
    };
    FoundrySubprocess::spawn_with_env_overrides(&url, label, 1, &env)
        .await
        .unwrap_or_else(|e| panic!("start a Foundry server: {e}"))
}

/// "both servers start at the same moment".
pub async fn when_both_start(world: &mut FoundryWorld) {
    let (a, b) = tokio::join!(spawn_server(world, ""), spawn_server(world, "b"));
    world.eip.process = Some(a);
    world.iis.second = Some(b);
}

/// "Foundry runs as two servers on one database, the second with a different
/// instance key set by the operator".
pub async fn given_two_servers_two_keys(world: &mut FoundryWorld) {
    ensure_double(world).await;
    configure(world, KeySetting::Operator);
    world.eip.spec.in_process_worker = false;
    apply(world);
    let first = spawn_server(world, "").await;
    world.iis.instance_key = Some(OTHER_OPERATOR_KEY.into());
    apply(world);
    let second = spawn_server(world, "b").await;
    world.iis.instance_key = Some(OPERATOR_KEY.into());
    apply(world);
    world.eip.process = Some(first);
    world.iis.second = Some(second);
}

fn second_base(world: &FoundryWorld) -> String {
    let p = world
        .iis
        .second
        .as_ref()
        .expect("a second Foundry server runs");
    format!("http://{}", p.main_addr)
}

// ===========================================================================
// Restarts
// ===========================================================================

fn key_file(world: &FoundryWorld) -> PathBuf {
    world
        .iis
        .data_dir
        .clone()
        .expect("the scenario gave Foundry a data directory")
        .join(KEY_FILE)
}

/// "this Foundry has since restarted <how>" / "this Foundry restarts <how>".
pub async fn restart(world: &mut FoundryWorld, how: Restart) {
    world.iis.file_before = std::fs::read(key_file(world)).ok();
    match how {
        Restart::Same => {}
        Restart::OtherOperatorKey => {
            world.iis.instance_key = Some(OTHER_OPERATOR_KEY.into());
            world.iis.legacy_key = None;
        }
        Restart::SameKeyNewName => {
            world.iis.instance_key = world.iis.legacy_key.take();
            assert!(
                world.iis.instance_key.is_some(),
                "precondition: the legacy name held the key"
            );
        }
        Restart::WithoutEnvironmentApp => world.iis.environment_app = false,
        Restart::UnreadableKeyFile => {
            // The file is there and holds no key: no operator key is set
            // either, so this Foundry reads no instance key at all (I-31).
            let file = key_file(world);
            world.iis.instance_key = None;
            world.iis.legacy_key = None;
            let _ = std::fs::remove_file(&file);
            write_private(&file, b"this is not an instance key\n");
            world.iis.file_before = Some(std::fs::read(&file).expect("the planted file"));
        }
        Restart::KeyItWasSealedWith => {
            // The operator's backup: the key the stored secrets key was
            // sealed with, set again, which is the restore I-26 asks for.
            world.iis.instance_key = Some(OPERATOR_KEY.into());
            world.iis.legacy_key = None;
        }
        Restart::OtherKeyFile => {
            // Another server's file: a valid key, but not the one that
            // sealed the stored secrets key.
            let file = key_file(world);
            assert!(
                file.exists(),
                "precondition: Foundry made {}",
                file.display()
            );
            std::fs::remove_file(&file).expect("remove the key file");
            write_private(&file, format!("{OTHER_OPERATOR_KEY}\n").as_bytes());
        }
    }
    boot(world).await;
}

/// "the operator's standalone process restarts".
pub async fn when_process_restarts(world: &mut FoundryWorld) {
    eip::capture_before(world).await;
    eip::restart_process(world).await;
}

// ===========================================================================
// Pages and forms
// ===========================================================================

fn hrefs(body: &str) -> Vec<String> {
    let doc = parse(body);
    select_all(&doc, "a[href]")
        .into_iter()
        .filter_map(|a| a.value().attr("href").map(str::to_string))
        .collect()
}

/// The text of every link and button on `body`.
fn clickable_texts(body: &str) -> Vec<String> {
    let doc = parse(body);
    select_all(&doc, "a, button, input[type=submit]")
        .into_iter()
        .map(|e| {
            let text = e.text().collect::<String>().trim().to_string();
            if text.is_empty() {
                e.value().attr("value").unwrap_or("").to_string()
            } else {
                text
            }
        })
        .collect()
}

/// A form on `body` with a button (or submit input) reading `label`: its
/// action and its hidden fields.
fn form_with_button(body: &str, label: &str) -> Option<(String, Vec<(String, String)>)> {
    let doc = parse(body);
    let buttons = scraper::Selector::parse("button, input[type=submit]").expect("selector");
    let hidden = scraper::Selector::parse("input[type=hidden][name]").expect("selector");
    select_all(&doc, "form").into_iter().find_map(|form| {
        let has = form.select(&buttons).any(|b| {
            let text = b.text().collect::<String>();
            text.trim() == label || b.value().attr("value") == Some(label)
        });
        has.then(|| {
            let fields = form
                .select(&hidden)
                .map(|i| {
                    (
                        i.value().attr("name").unwrap_or("").to_string(),
                        i.value().attr("value").unwrap_or("").to_string(),
                    )
                })
                .collect();
            (
                form.value().attr("action").unwrap_or("").to_string(),
                fields,
            )
        })
    })
}

/// The Slack app form (the one holding a `client_secret` input): its action
/// and every named input with its value.
fn slack_form(body: &str) -> Option<(String, Vec<(String, String)>)> {
    let doc = parse(body);
    let inputs = scraper::Selector::parse("input[name]").expect("selector");
    select_all(&doc, "form").into_iter().find_map(|form| {
        let fields: Vec<(String, String)> = form
            .select(&inputs)
            .map(|i| {
                (
                    i.value().attr("name").unwrap_or("").to_string(),
                    i.value().attr("value").unwrap_or("").to_string(),
                )
            })
            .collect();
        fields.iter().any(|(n, _)| n == "client_secret").then(|| {
            (
                form.value().attr("action").unwrap_or("").to_string(),
                fields,
            )
        })
    })
}

fn slack_fields(
    client_id: &str,
    client_secret: &str,
    signing_secret: &str,
) -> Vec<(String, String)> {
    vec![
        ("client_id".into(), client_id.into()),
        ("client_secret".into(), client_secret.into()),
        ("signing_secret".into(), signing_secret.into()),
    ]
}

fn answer(world: &FoundryWorld) -> Answer {
    world
        .eip
        .when_answer
        .clone()
        .unwrap_or_else(|| tm::last(world).clone())
}

fn answered(answer: &Answer, what: &str) {
    assert!(
        answer.status.is_success(),
        "{what}: the page answered; {}",
        tm::describe(answer)
    );
}

fn seen(world: &FoundryWorld, answer: &Answer) -> String {
    world.eip.names.as_scenario(&eip::text(answer))
}

async fn instance_page(world: &mut FoundryWorld, who: &str) -> Answer {
    eip::get(world, who, INSTANCE_INTEGRATIONS).await
}

/// "<who> opens the instance integrations page".
pub async fn when_open(world: &mut FoundryWorld, who: &str) {
    eip::when_open(world, who, INSTANCE_INTEGRATIONS).await;
}

/// "Priya follows "Integrations" on the instance admin dashboard".
pub async fn when_follow_dashboard(world: &mut FoundryWorld, who: &str) {
    let dashboard = eip::get(world, who, INSTANCE_DASHBOARD).await;
    answered(&dashboard, "the instance admin dashboard");
    let links = link_hrefs(&dashboard.body, "Integrations");
    assert_eq!(
        links.len(),
        1,
        "{who} finds one \"Integrations\" link on the instance admin dashboard (I-1); {}",
        tm::describe(&dashboard)
    );
    eip::when_open(world, who, &links[0]).await;
}

/// Submit the instance page's form whose button reads `button`, as a click
/// would, and follow the answer.
async fn choose(world: &mut FoundryWorld, who: &str, button: Button) -> Answer {
    let page = instance_page(world, who).await;
    answered(&page, "the instance integrations page");
    let (action, fields) = form_with_button(&page.body, button.copy()).unwrap_or_else(|| {
        panic!(
            "{who} finds {:?} on the instance integrations page; {}",
            button.copy(),
            tm::describe(&page)
        )
    });
    let posted = eip::post(world, who, &action, &fields, true).await;
    eip::follow(world, who, posted).await
}

/// "Priya chooses <button> on the instance integrations page".
pub async fn when_choose(world: &mut FoundryWorld, who: &str, button: Button) {
    eip::capture_before(world).await;
    let answer = choose(world, who, button).await;
    world.eip.when_answer = Some(answer);
}

async fn save_slack_app(
    world: &mut FoundryWorld,
    who: &str,
    client_id: &str,
    client_secret: &str,
    signing_secret: &str,
) -> Answer {
    let page = instance_page(world, who).await;
    answered(&page, "the instance integrations page");
    let (action, mut fields) = slack_form(&page.body).unwrap_or_else(|| {
        panic!(
            "{who} finds the Slack app form on the instance integrations page, the only place she \
             enters or replaces this Foundry's Slack app: with no form there she cannot paste a \
             regenerated secret or another app's credentials at all, and Slack stays on whatever \
             was entered once. Render the form in the page's Slack section whenever a secrets key \
             seals credentials - over a saved app in effect too, with that app's client ID \
             pre-filled and both secret fields empty; {}",
            tm::describe(&page)
        )
    });
    fields.retain(|(n, _)| !["client_id", "client_secret", "signing_secret"].contains(&n.as_str()));
    fields.extend(slack_fields(client_id, client_secret, signing_secret));
    let posted = eip::post(world, who, &action, &fields, true).await;
    eip::follow(world, who, posted).await
}

/// "Priya saves the Slack app with client ID …, client secret … and signing secret …".
pub async fn when_save_slack_app(
    world: &mut FoundryWorld,
    who: &str,
    client_id: &str,
    client_secret: &str,
    signing_secret: &str,
) {
    eip::capture_before(world).await;
    let answer = save_slack_app(world, who, client_id, client_secret, signing_secret).await;
    world.eip.when_answer = Some(answer);
}

/// "<who> posts a <door> request [anyway|again]": the door posted directly, as a
/// stale tab or a forged form would, with a valid form token.
pub async fn when_post_door(world: &mut FoundryWorld, who: &str, door: InstanceDoor) {
    // The replace door's Then reads the stored key and the Activity against
    // what they were; the other doors have their own Thens.
    if matches!(door, InstanceDoor::Replace | InstanceDoor::StartOver) {
        remember(world).await;
    }
    eip::capture_before(world).await;
    let posted = eip::post(world, who, door.path(), &door.fields(), true).await;
    let answer = if posted.status.is_redirection() {
        eip::follow(world, who, posted).await
    } else {
        posted
    };
    world.eip.when_answer = Some(answer);
}

// ---- product-made preconditions --------------------------------------------

/// "Priya has generated the secrets key" (through the page, as she would).
pub async fn given_generated(world: &mut FoundryWorld) {
    let answer = choose(world, "Priya", Button::Generate).await;
    assert!(
        eip::text(&answer).contains("Secrets key generated."),
        "precondition: Priya generated the secrets key on the instance integrations page; {}",
        tm::describe(&answer)
    );
}

/// "Priya has saved the Slack app <client id>" (the story's planted secrets).
pub async fn given_saved_app(world: &mut FoundryWorld) {
    let answer = save_slack_app(world, "Priya", CLIENT_ID, CLIENT_SECRET, SIGNING_SECRET).await;
    assert!(
        eip::text(&answer).contains("Saved."),
        "precondition: Priya saved the Slack app {CLIENT_ID}; {}",
        tm::describe(&answer)
    );
}

/// "Priya has rotated the Slack app's signing secret": the saved app's own
/// client ID, the client secret field left blank (the saved one is kept) and
/// the secret Slack regenerated, entered on the page as she would.
pub async fn given_rotated_signing_secret(world: &mut FoundryWorld) {
    let answer = save_slack_app(world, "Priya", CLIENT_ID, "", ROTATED_SIGNING_SECRET).await;
    assert!(
        eip::text(&answer).contains("Saved."),
        "precondition: Priya replaced the Slack app {CLIENT_ID}'s signing secret, leaving the \
         client secret blank; {}",
        tm::describe(&answer)
    );
}

/// "Priya has connected Canzan Labs to Slack with this Foundry's app": Add to
/// Slack through the product, the code exchanged with the app's client secret.
pub async fn given_connected(world: &mut FoundryWorld) {
    ensure_double(world).await;
    let answer = eip::connect_slack(
        world,
        "Priya",
        Approval::Approve(SlackTeam::named("Canzan Labs")),
    )
    .await;
    eip::went_through(&answer, "Priya's Add to Slack");
    assert!(
        eip::text(&answer).contains("Connected to Canzan Labs"),
        "precondition: Priya reads that Canzan Labs is connected; {}",
        tm::describe(&answer)
    );
}

// ---- the confirm a submission waits behind (I-14) ---------------------------

/// The words I-14 carries whatever the count is and whichever app is current:
/// the submission is waiting and nothing is saved yet.
const WAITING: [&str; 2] = [
    "is connected through the current Slack app",
    "Save the new app?",
];

/// "Priya has submitted the Slack app <id> with both of its secrets": the save
/// form filled in and posted as she would, which with a workspace connected
/// through the current app leaves the submission waiting on the confirm page.
pub async fn given_submitted_other_app(world: &mut FoundryWorld) {
    let answer = save_slack_app(
        world,
        "Priya",
        OTHER_CLIENT_ID,
        OTHER_CLIENT_SECRET,
        OTHER_SIGNING_SECRET,
    )
    .await;
    let text = eip::text(&answer);
    assert!(
        WAITING.iter().all(|words| text.contains(words)),
        "precondition: Priya's submission of the Slack app {OTHER_CLIENT_ID} waits for her \
         confirmation instead of taking effect, because a workspace is connected through the \
         app in effect: she must read what the change costs those workspaces before anything \
         moves. Answer the save of a different client ID with the confirm page while Slack \
         connections exist; {}",
        tm::describe(&answer)
    );
}

/// The confirm page as `who` opens it.
async fn confirm_page(world: &mut FoundryWorld, who: &str) -> Answer {
    eip::get(world, who, SLACK_CONFIRM_DOOR).await
}

/// "Priya has opened the confirm page twice without choosing anything": a
/// browser prefetch and a reload, neither of which may change a thing.
pub async fn given_prefetched_confirm(world: &mut FoundryWorld) {
    for _ in 0..2 {
        let page = confirm_page(world, "Priya").await;
        let text = eip::text(&page);
        assert!(
            page.status.is_success() && WAITING.iter().all(|words| text.contains(words)),
            "precondition: opening the confirm page shows Priya the submission still waiting, \
             and reading a page never decides anything; {}",
            tm::describe(&page)
        );
    }
}

/// Post the confirm door as `who` would from a stale tab: nothing but the
/// form token, and the answer followed as a browser follows it.
async fn post_confirm(world: &mut FoundryWorld, who: &str) -> Answer {
    let posted = eip::post(world, who, SLACK_CONFIRM_DOOR, &[], true).await;
    eip::follow(world, who, posted).await
}

/// "<who> has posted a Slack confirm request": another instance admin's
/// confirm, which must decide nothing about Priya's submission.
pub async fn given_posted_confirm(world: &mut FoundryWorld, who: &str) {
    let answer = post_confirm(world, who).await;
    eip::went_through(&answer, &format!("{who}'s confirm"));
}

/// Submit the confirm page's own form, as a click would, and follow it.
async fn choose_on_confirm(world: &mut FoundryWorld, who: &str, button: Button) -> Answer {
    let page = confirm_page(world, who).await;
    answered(&page, "the Slack confirm page");
    let (action, fields) = form_with_button(&page.body, button.copy()).unwrap_or_else(|| {
        panic!(
            "{who} finds {:?} on the confirm page, the one control that lets a waiting \
             submission take effect: without it she has read what the change costs and has no \
             way to make it, and the app she entered is lost. Offer the control on the confirm \
             page, posting the confirm door; {}",
            button.copy(),
            tm::describe(&page)
        )
    });
    let posted = eip::post(world, who, &action, &fields, true).await;
    eip::follow(world, who, posted).await
}

/// "Priya chooses "Save the new app" on the confirm page".
pub async fn when_choose_on_confirm(world: &mut FoundryWorld, who: &str, button: Button) {
    eip::capture_before(world).await;
    let answer = choose_on_confirm(world, who, button).await;
    world.eip.when_answer = Some(answer);
}

/// "Priya has saved the new app from the confirm page".
pub async fn given_chose_save_new_app(world: &mut FoundryWorld) {
    let answer = choose_on_confirm(world, "Priya", Button::SaveNewApp).await;
    assert!(
        eip::text(&answer).contains("Saved."),
        "precondition: Priya's confirmation saved the Slack app {OTHER_CLIENT_ID}; {}",
        tm::describe(&answer)
    );
}

/// "<who> is on the Slack confirm page": the submission is waiting at its own
/// address, so a reload of the answer never re-posts the secrets she typed.
pub fn then_on_confirm_page(world: &FoundryWorld, who: &str) {
    let answer = answer(world);
    assert!(
        answer.status.is_success() && answer.path.split('?').next() == Some(SLACK_CONFIRM_DOOR),
        "{who} reads the waiting submission on the confirm page at its own address, reached by a \
         redirect: answered in place, a reload posts both secrets again, and she has no address \
         to come back to. Redirect the save of a different client ID to the confirm page while \
         Slack connections exist; {}",
        tm::describe(&answer)
    );
}

/// "no Slack app is waiting for Priya's confirmation": the confirm address
/// holds no submission - either because this Foundry has no such page at all,
/// or because the page there says nothing is waiting.
pub async fn then_nothing_waiting(world: &mut FoundryWorld) {
    let page = confirm_page(world, "Priya").await;
    let text = eip::text(&page);
    let waiting = page.status.is_success() && WAITING.iter().all(|words| text.contains(words));
    assert!(
        !waiting,
        "nothing is waiting for Priya's confirmation: she replaced a secret of the app already in \
         effect, which switches no workspace to another app and so has nothing to warn her about. \
         A submission left waiting here asks her to confirm a change she already made, in words \
         about workspaces that keep posting through the old app, and the rotation she was told was \
         saved can still be applied later. Hold a submission only where it names an app other \
         than the one in effect; {}",
        tm::describe(&page)
    );
}

/// "<who>'s answer is this Foundry's integrations page": the door answered
/// with the page, not an error and not a dead end.
pub fn then_answers_integrations_page(world: &FoundryWorld, who: &str) {
    let answer = answer(world);
    assert!(
        answer.status.is_success() && eip::text(&answer).contains("Integrations for this Foundry"),
        "{who} is answered with this Foundry's integrations page: a confirm that decides nothing \
         still tells its reader where she is, instead of an error or a blank end. Answer the \
         page; {}",
        tm::describe(&answer)
    );
}

// ---- the remove this Foundry's Slack app asks about (I-15) -----------------

/// The question I-15 asks whatever the connected count is: read on its own
/// page, with nothing removed yet.
const REMOVE_QUESTION: &str = "Remove the Slack app from this Foundry?";

/// The remove page as `who` opens it.
async fn remove_page(world: &mut FoundryWorld, who: &str) -> Answer {
    eip::get(world, who, SLACK_REMOVE_DOOR).await
}

/// "a browser has already opened the Slack remove page once": a link preview
/// or a prefetch asked for the address, with nobody choosing anything.
pub async fn given_prefetched_remove(world: &mut FoundryWorld) {
    let page = remove_page(world, "Priya").await;
    let text = eip::text(&page);
    assert!(
        page.status.is_success() && text.contains(REMOVE_QUESTION),
        "precondition: the remove page asks Priya whether to remove this Foundry's Slack app, and \
         reading it decides nothing; {}",
        tm::describe(&page)
    );
}

/// Follow the instance page's own Slack control as a click would: a link is
/// opened, a form is submitted.
async fn choose_slack_control(
    world: &mut FoundryWorld,
    who: &str,
    control: SlackControl,
) -> Answer {
    let page = instance_page(world, who).await;
    answered(&page, "the instance integrations page");
    let label = control.label();
    if let Some(href) = link_hrefs(&page.body, label).first() {
        return eip::get(world, who, href).await;
    }
    let (action, fields) = form_with_button(&page.body, label).unwrap_or_else(|| {
        panic!(
            "{who} finds {label:?} beside the Slack app she entered on the instance integrations \
             page: it is the only way she replaces or retires this Foundry's Slack app from the \
             browser, and without it retiring Slack is an environment edit and a restart again. \
             Offer {label:?} in the page's Slack section over a saved app in effect; {}",
            tm::describe(&page)
        )
    });
    let posted = eip::post(world, who, &action, &fields, true).await;
    eip::follow(world, who, posted).await
}

/// "Priya chooses "Remove" for Slack on the instance integrations page".
pub async fn when_choose_slack_control(world: &mut FoundryWorld, who: &str, control: SlackControl) {
    eip::capture_before(world).await;
    let answer = choose_slack_control(world, who, control).await;
    world.eip.when_answer = Some(answer);
}

/// "<who> is on the Slack remove page": the question is asked at its own
/// address, so Priya can read it, leave it and come back to it.
pub fn then_on_remove_page(world: &FoundryWorld, who: &str) {
    let answer = answer(world);
    assert!(
        answer.status.is_success() && answer.path.split('?').next() == Some(SLACK_REMOVE_DOOR),
        "{who} reads what a removal stops on the remove page at its own address: answered \
         anywhere else she either removes Slack without being asked, or has no address to come \
         back to. Answer the Remove control with the remove page; {}",
        tm::describe(&answer)
    );
}

/// Submit the remove page's own control, as a click would, and follow it.
async fn choose_on_remove_page(world: &mut FoundryWorld, who: &str, button: Button) -> Answer {
    let page = remove_page(world, who).await;
    answered(&page, "the Slack remove page");
    let (action, fields) = form_with_button(&page.body, button.copy()).unwrap_or_else(|| {
        panic!(
            "{who} finds {:?} on the remove page, the one control that carries the removal out: \
             without it she has read what a removal stops and has no way to make it. Offer the \
             control on the remove page, posting the remove door; {}",
            button.copy(),
            tm::describe(&page)
        )
    });
    let posted = eip::post(world, who, &action, &fields, true).await;
    eip::follow(world, who, posted).await
}

/// "Priya chooses "Remove" on the Slack remove page".
pub async fn when_choose_on_remove_page(world: &mut FoundryWorld, who: &str, button: Button) {
    eip::capture_before(world).await;
    let answer = choose_on_remove_page(world, who, button).await;
    world.eip.when_answer = Some(answer);
}

/// "Priya has removed the Slack app" (from the remove page, as she would).
pub async fn given_removed_app(world: &mut FoundryWorld) {
    let answer = choose_on_remove_page(world, "Priya", Button::RemoveApp).await;
    assert!(
        eip::text(&answer).contains("Removed."),
        "precondition: Priya removed this Foundry's Slack app from the remove page; {}",
        tm::describe(&answer)
    );
}

/// "Priya opens the Slack remove page".
pub async fn when_open_remove(world: &mut FoundryWorld, who: &str) {
    eip::when_open(world, who, SLACK_REMOVE_DOOR).await;
}

/// "Priya is offered both Replace and Remove for Slack": the app she entered
/// here is hers to change or to retire from the browser (US-IIS-05).
pub async fn then_slack_controls(world: &mut FoundryWorld, who: &str) {
    let page = instance_page(world, who).await;
    answered(&page, "the instance integrations page");
    for control in [SlackControl::Replace, SlackControl::Remove] {
        let label = control.label();
        assert!(
            clickable_texts(&page.body).iter().any(|t| t == label),
            "{who} is offered {label:?} beside the Slack app she entered: without both controls \
             on the page, switching or retiring this Foundry's Slack app is an environment edit \
             and a restart again, which is the job this page took over. Offer Replace and Remove \
             over the app saved here; {}",
            tm::describe(&page)
        );
    }
}

/// "Priya is offered neither Replace nor Remove for Slack": the app in effect
/// is Foundry's environment's, which no browser control may change (D7).
pub async fn then_no_slack_controls(world: &mut FoundryWorld, who: &str) {
    let page = instance_page(world, who).await;
    answered(&page, "the instance integrations page");
    for control in [SlackControl::Replace, SlackControl::Remove] {
        let label = control.label();
        assert!(
            !clickable_texts(&page.body).iter().any(|t| t == label),
            "{who} is offered no {label:?} for Slack while the app in effect comes from Foundry's \
             environment: a control there either does nothing she can see or takes the instance's \
             Slack away behind the operator's back, and the environment's app would come back on \
             the next restart anyway. Offer Replace and Remove only over the app saved here; {}",
            tm::describe(&page)
        );
    }
    assert!(
        hrefs(&page.body).iter().all(|h| h != SLACK_REMOVE_DOOR)
            && form_with_button(&page.body, SlackControl::Remove.label()).is_none(),
        "{who} is given no way at all to the remove door while the environment's app is in \
         effect, by any name; {}",
        tm::describe(&page)
    );
}

/// "the Slack app Foundry's environment sets is still in effect, with its
/// activity unchanged": the refused remove took nothing away - the page still
/// names the environment's app, no removal was recorded, and Add to Slack
/// still asks Slack for that app.
pub async fn then_environment_app_unchanged(world: &mut FoundryWorld) {
    let page = instance_page(world, "Priya").await;
    answered(&page, "Priya's instance integrations page");
    let text = seen(world, &page);
    assert!(
        text.contains(&format!(
            "Slack: set in Foundry's environment, app {CLIENT_ID}"
        )),
        "the page still reads that the Slack app comes from Foundry's environment: a remove that \
         ran anyway leaves the instance with no Slack the operator can see, and the environment's \
         app back on the next restart. Refuse the remove while the environment's app is in \
         effect, before anything is deleted; {}",
        tm::describe(&page)
    );
    let lines = texts_of(&page.body, ACTIVITY);
    assert!(
        !lines.iter().any(|l| l.contains("removed the Slack app")),
        "the Activity list records no removal, because nothing was removed: a recorded line tells \
         a reader this Foundry's Slack app is gone when it is not. Record the removal only where \
         it commits; it lists {lines:?}"
    );
    then_approval_for(world, CLIENT_ID).await;
}

// ===========================================================================
// Then: the instance page
// ===========================================================================

/// "Priya is offered | not offered <button>".
pub fn then_button(world: &FoundryWorld, who: &str, button: Button, offer: Offer) {
    let answer = answer(world);
    answered(&answer, who);
    // "Not offered" also means no link or other control carries the copy, so
    // a link styled as a button cannot make it pass.
    let anywhere = clickable_texts(&answer.body)
        .iter()
        .any(|t| t == button.copy());
    assert_eq!(
        form_with_button(&answer.body, button.copy()).is_some() && anywhere,
        offer.0,
        "{who} is {}offered {:?}; {}",
        if offer.0 { "" } else { "not " },
        button.copy(),
        tm::describe(&answer)
    );
}

/// "Priya is offered no way to enter the Slack app".
pub fn then_no_slack_form(world: &FoundryWorld, who: &str) {
    let answer = answer(world);
    answered(&answer, who);
    assert!(
        slack_form(&answer.body).is_none(),
        "{who} is offered no Slack app form; {}",
        tm::describe(&answer)
    );
}

/// "Priya sees the redirect URL <r> and the events URL <e>".
pub fn then_addresses(world: &FoundryWorld, redirect: &str, events: &str) {
    let answer = answer(world);
    answered(&answer, "Priya");
    for (selector, want) in [
        ("[data-slack-redirect-url]", redirect),
        ("[data-slack-events-url]", events),
    ] {
        let shown: Vec<String> = texts_of(&answer.body, selector)
            .into_iter()
            .map(|t| world.eip.names.as_scenario(&t))
            .collect();
        assert_eq!(
            shown,
            vec![want.to_string()],
            "the page shows {want} at {selector}; {}",
            tm::describe(&answer)
        );
    }
}

/// "the manifest shown equals the one on the Slack setup page".
pub async fn then_manifest_matches(world: &mut FoundryWorld) {
    let answer = answer(world);
    answered(&answer, "Priya");
    let here = texts_of(&answer.body, "pre[data-slack-manifest]");
    let setup = eip::get(world, "Priya", SLACK_SETUP).await;
    let there = texts_of(&setup.body, "pre[data-slack-manifest]");
    assert!(
        here.len() == 1 && !here[0].is_empty(),
        "the instance page shows one manifest; {}",
        tm::describe(&answer)
    );
    assert_eq!(
        here, there,
        "the instance page's manifest equals the setup page's"
    );
}

/// "the FOUNDRY_PUBLIC_URL warning comes before the Slack addresses".
pub fn then_warning_first(world: &FoundryWorld) {
    let answer = answer(world);
    answered(&answer, "Priya");
    let text = seen(world, &answer);
    let warning = text.find("FOUNDRY_PUBLIC_URL is not set");
    let address = text.find("/workspace/integrations/slack/return");
    assert!(
        matches!((warning, address), (Some(w), Some(a)) if w < a),
        "I-29 comes before the Slack addresses; {}",
        tm::describe(&answer)
    );
}

/// "Priya is on the instance integrations page".
pub fn then_on_instance_page(world: &FoundryWorld, who: &str) {
    let answer = answer(world);
    assert!(
        answer.status.is_success()
            && answer.path.split('?').next() == Some(INSTANCE_INTEGRATIONS)
            && eip::text(&answer).contains("Integrations for this Foundry"),
        "{who} is on the instance integrations page; {}",
        tm::describe(&answer)
    );
}

/// "<who> reads these sentences in this order" (I-20 on the Slack setup
/// guide): every sentence the table lists is on the page in front of them, and
/// each one comes after the one above it. Order is the observation, not a
/// nicety: the operator's alternative is a footnote after the steps, and a
/// guide that puts it first tells her to go to an operator again.
pub fn then_reads_in_order(world: &FoundryWorld, who: &str, sentences: &[String]) {
    let answer = answer(world);
    answered(&answer, &format!("{who}'s page"));
    let text = seen(world, &answer);
    let mut read_so_far = 0usize;
    for (nth, sentence) in sentences.iter().enumerate() {
        match text[read_so_far..].find(sentence.as_str()) {
            Some(at) => read_so_far += at + sentence.len(),
            None => {
                let where_instead = if text.contains(sentence.as_str()) {
                    "it is on the page, but earlier than the sentence above it"
                } else {
                    "it is nowhere on the page"
                };
                panic!(
                    "{who} reads {sentence:?} here, as the {}. of the sentences this page \
                     promises its reader, after the ones above it; {where_instead}, so a reader \
                     sent to this guide is not told this; make the page say it, in these words \
                     and in this order; {}",
                    nth + 1,
                    tm::describe(&answer)
                )
            }
        }
    }
}

/// "nothing <who> reads there says <phrase>": the phrase is absent from the
/// page in front of them. The same reading found the sentences the page does
/// promise, which is what tells an absent phrase from a page nobody read.
pub fn then_reads_nothing_saying(world: &FoundryWorld, who: &str, phrase: &str) {
    let answer = answer(world);
    answered(&answer, &format!("{who}'s page"));
    let text = seen(world, &answer);
    assert!(
        !text.contains(phrase),
        "nothing {who} reads here says {phrase:?}, because this page no longer asks its reader \
         for that; remove the sentence that says it; {}",
        tm::describe(&answer)
    );
}

/// "the instance integrations page reads <words>" (Priya's view, now).
pub async fn then_page_reads(world: &mut FoundryWorld, words: &str) {
    let page = instance_page(world, "Priya").await;
    answered(&page, "Priya's instance integrations page");
    let text = seen(world, &page);
    assert!(
        text.contains(words),
        "the instance integrations page reads {words:?}; {}",
        tm::describe(&page)
    );
}

/// "the instance integrations page does not name the instance key file": no
/// words of the key file reach Priya's page (I-25 is removed).
pub async fn then_page_does_not_name_key_file(world: &mut FoundryWorld) {
    let page = instance_page(world, "Priya").await;
    answered(&page, "Priya's instance integrations page");
    let text = seen(world, &page);
    assert!(
        !text.contains("instance.key") && !text.contains("Back up this file"),
        "the instance integrations page names the key file; {}",
        tm::describe(&page)
    );
}

/// "this Foundry still has no secrets key": Priya's page states no stored key
/// and the activity records no generation.
pub async fn then_still_no_secrets_key(world: &mut FoundryWorld) {
    let page = instance_page(world, "Priya").await;
    answered(&page, "Priya's instance integrations page");
    let text = eip::text(&page);
    let lines = texts_of(&page.body, ACTIVITY);
    assert!(
        !text.contains("Secrets key: set") && !text.contains("Secrets key generated"),
        "this Foundry has no secrets key; {}",
        tm::describe(&page)
    );
    assert!(
        !lines
            .iter()
            .any(|l| l.contains("generated the secrets key")),
        "the activity records no generation; {lines:?}"
    );
}

/// "the instance integrations activity reads <line> [exactly once]".
pub async fn then_activity(world: &mut FoundryWorld, line: &str, once: bool) {
    let page = instance_page(world, "Priya").await;
    answered(&page, "Priya's instance integrations page");
    let lines = texts_of(&page.body, ACTIVITY);
    let n = lines.iter().filter(|l| l.contains(line)).count();
    assert!(
        if once { n == 1 } else { n >= 1 },
        "the instance activity reads {line:?}{}; it lists {lines:?}",
        if once { " exactly once" } else { "" }
    );
}

/// "the instance integrations activity reads these lines in this order": the
/// whole list Priya reads, in reading order, and nothing else. The population
/// is the assertion: a line with the wrong words, a second line for one
/// change, or a stored action rendered by the generic fallback ("slack app
/// replaced") all show up here, which a contains-one-line reading hides.
pub async fn then_activity_lines(world: &mut FoundryWorld, lines: &[String]) {
    let page = instance_page(world, "Priya").await;
    answered(&page, "Priya's instance integrations page");
    let tidy = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let read: Vec<String> = texts_of(&page.body, ACTIVITY)
        .iter()
        .map(|l| tidy(l))
        .collect();
    let want: Vec<String> = lines.iter().map(|l| tidy(l)).collect();
    assert_eq!(
        read,
        want,
        "the instance integrations Activity list reads exactly these lines, newest first: each \
         change this Foundry recorded is one line in I-18's words, naming who made it and the \
         Slack app it names. A missing line means the change was never recorded; different words \
         mean a reader cannot tell a replacement from a first save (or reads a raw action name); \
         an extra line means one change was recorded twice. Record the change once and render it \
         in I-18's words; {}",
        tm::describe(&page)
    );
}

/// "the Slack app <id> is still in effect, with its secrets and its activity
/// unchanged": the refusal left the whole saved app where it was - the page
/// names it with both secrets set, no replacement was recorded, Add to Slack
/// still asks Slack for it, and an event signed with the secret it was saved
/// with still verifies (so no version of a half-saved app took effect).
pub async fn then_saved_app_unchanged(world: &mut FoundryWorld, client_id: &str) {
    let page = instance_page(world, "Priya").await;
    answered(&page, "Priya's instance integrations page");
    let text = seen(world, &page);
    for words in [
        format!("Slack: set up here · app {client_id}"),
        "Client secret: set".to_string(),
        "Signing secret: set".to_string(),
    ] {
        assert!(
            text.contains(&words),
            "the page still reads {words:?}: a refused submission changes no saved app, so the \
             app Priya already entered stays in effect with both its secrets. Refuse before \
             anything is stored; {}",
            tm::describe(&page)
        );
    }
    let lines = texts_of(&page.body, ACTIVITY);
    assert!(
        !lines.iter().any(|l| l.contains("replaced the Slack app")),
        "the Activity list records no replacement, because nothing was replaced: a recorded line \
         tells a reader the app changed when it did not. Write the activity line only where the \
         change commits; it lists {lines:?}"
    );
    then_approval_for(world, client_id).await;
    let double = eip::slack_double(world);
    let base = eip::base(world);
    let (verified, detail) = events_verify(&double, &base, SIGNING_SECRET).await;
    assert!(
        verified,
        "Slack's events still verify with the signing secret the saved app was entered with: a \
         refusal that stored or cleared part of the submission leaves Slack's events failing on a \
         secret nobody changed. Keep the saved app untouched until a submission is accepted \
         whole; {detail}"
    );
}

/// Post Slack's URL verification challenge, signed with `secret`, to the
/// events address of the Foundry at `base`; `true` when Foundry verified it
/// (Slack reads its own challenge back).
async fn events_verify(double: &sd::SlackDouble, base: &str, secret: &str) -> (bool, String) {
    let challenge = format!("iis-challenge-{}", uuid::Uuid::new_v4().simple());
    let (status, body) = double
        .post_event(
            base,
            SLACK_EVENTS,
            &sd::url_verification_envelope(&challenge),
            Some(secret),
            Duration::ZERO,
        )
        .await;
    (
        status.is_success() && body.contains(&challenge),
        format!("{base}{SLACK_EVENTS} answered {status}: {body}"),
    )
}

/// The same challenge, kept as Foundry's own answer: a removal must leave it
/// refused as unauthorised, not merely unverified.
async fn events_answer(
    double: &sd::SlackDouble,
    base: &str,
    secret: &str,
) -> (reqwest::StatusCode, String) {
    let challenge = format!("iis-challenge-{}", uuid::Uuid::new_v4().simple());
    let (status, body) = double
        .post_event(
            base,
            SLACK_EVENTS,
            &sd::url_verification_envelope(&challenge),
            Some(secret),
            Duration::ZERO,
        )
        .await;
    (
        status,
        format!("{base}{SLACK_EVENTS} answered {status}: {body}"),
    )
}

/// "the form keeps the client ID <id> and leaves both secrets empty", and
/// "the Slack app form offers the client ID <id> with both secret fields
/// empty": one reading of the form in front of Priya, for a refusal that
/// hands her typing back and for the replace form a saved app is offered.
pub fn then_form_kept(world: &FoundryWorld, client_id: &str) {
    let answer = answer(world);
    let (_, fields) = slack_form(&answer.body).unwrap_or_else(|| {
        panic!(
            "Priya is shown the Slack app form here, holding the client ID {client_id:?} and no \
             secret: it is how she enters an app, how a refusal hands her typing back, and how \
             she replaces a saved app's secrets. A page without it leaves her nothing to type \
             into and nowhere to read what she typed. Render the form in the page's Slack \
             section, with the client ID in effect (or the one just refused) and both secret \
             fields empty; {}",
            tm::describe(&answer)
        )
    });
    let value = |name: &str| {
        fields
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    assert_eq!(value("client_id"), client_id, "the typed client ID is kept");
    assert_eq!(
        value("client_secret"),
        "",
        "the client secret field is empty"
    );
    assert_eq!(
        value("signing_secret"),
        "",
        "the signing secret field is empty"
    );
}

/// "Slack is still not set up on this Foundry": no app saved here, and no
/// workspace is offered Add to Slack.
pub async fn then_slack_not_set_up(world: &mut FoundryWorld) {
    let page = instance_page(world, "Priya").await;
    answered(&page, "Priya's instance integrations page");
    assert!(
        !eip::text(&page).contains("Slack: set up here"),
        "no Slack app is saved; {}",
        tm::describe(&page)
    );
    let workspace = eip::get(world, "Priya", WORKSPACE_INTEGRATIONS).await;
    answered(&workspace, "Canzan Labs' workspace integrations page");
    assert!(
        !WorkspaceOffer::AddToSlack.holds(&workspace),
        "Canzan Labs is not offered Add to Slack; {}",
        tm::describe(&workspace)
    );
}

// ===========================================================================
// Then: workspace pages, Slack, the board
// ===========================================================================

/// "Canzan Labs' workspace integrations page offers to connect Matrix".
pub async fn then_workspace_offers(world: &mut FoundryWorld, offer: WorkspaceOffer) {
    let page = eip::get(world, "Priya", WORKSPACE_INTEGRATIONS).await;
    answered(&page, "Canzan Labs' workspace integrations page");
    assert!(
        offer.holds(&page),
        "Canzan Labs' workspace integrations page offers {offer:?}; {}",
        tm::describe(&page)
    );
}

/// "Canzan Labs' workspace integrations page offers neither Add to Slack nor
/// to connect Matrix".
pub async fn then_workspace_offers_nothing(world: &mut FoundryWorld) {
    let page = eip::get(world, "Priya", WORKSPACE_INTEGRATIONS).await;
    answered(&page, "Canzan Labs' workspace integrations page");
    for offer in [WorkspaceOffer::AddToSlack, WorkspaceOffer::ConnectMatrix] {
        assert!(
            !offer.holds(&page),
            "Canzan Labs is not offered {offer:?}; {}",
            tm::describe(&page)
        );
    }
}

/// Ask every replica, at its own address, for `path` (as `who`) until each
/// answer holds `holds`, within the 60 s bound. The shared clock advances
/// 1 s per round (freshness and rate limits read it, ADR-IIS-004 r8); a
/// short real pause stays, because the reload period
/// (`FOUNDRY_INTEGRATIONS_RELOAD_MS`) is a timer, not a clock read.
async fn on_every_replica(
    world: &mut FoundryWorld,
    who: &str,
    path: &str,
    what: &str,
    holds: impl Fn(&Answer) -> bool,
) {
    let addrs = world
        .eip
        .replicas
        .as_ref()
        .expect("Foundry runs as replicas")
        .replica_addrs();
    let mut pending: Vec<String> = addrs.iter().map(|a| format!("http://{a}")).collect();
    let mut waited = Duration::ZERO;
    let wall = Instant::now();
    let mut last = String::new();
    while !pending.is_empty() {
        let mut still = Vec::new();
        for base in pending {
            let page = eip::get(world, who, &format!("{base}{path}")).await;
            if !(page.status.is_success() && holds(&page)) {
                last = tm::describe(&page);
                still.push(base);
            }
        }
        pending = still;
        if pending.is_empty() {
            break;
        }
        assert!(
            waited < LIVE_BOUND && wall.elapsed() < LIVE_BOUND,
            "within 60 seconds every replica: {what}; still not on {pending:?}; last: {last}"
        );
        if let Some(r) = &world.eip.replicas {
            r.fake_clock.advance(CLOCK_STEP);
        }
        waited += CLOCK_STEP;
        tokio::time::sleep(POLL).await;
    }
}

/// "within 60 seconds, without a restart, Canzan Labs' workspace integrations
/// page offers <offer> on every replica".
pub async fn then_every_replica_offers(world: &mut FoundryWorld, offer: WorkspaceOffer) {
    on_every_replica(
        world,
        "Priya",
        WORKSPACE_INTEGRATIONS,
        &format!("offers {offer:?}"),
        |page| offer.holds(page),
    )
    .await;
}

/// "within 60 seconds, without a restart, every replica verifies Slack's
/// events signed with <signer>": each replica is asked at its own address, so
/// the one that took the change cannot answer for the other. The shared clock
/// advances a second per round, as the other replica waits do.
pub async fn then_every_replica_verifies(world: &mut FoundryWorld, signer: Signer) {
    let double = eip::slack_double(world);
    let addrs = world
        .eip
        .replicas
        .as_ref()
        .expect("Foundry runs as replicas")
        .replica_addrs();
    let mut pending: Vec<String> = addrs.iter().map(|a| format!("http://{a}")).collect();
    let mut waited = Duration::ZERO;
    let wall = Instant::now();
    let mut last = String::new();
    while !pending.is_empty() {
        let mut still = Vec::new();
        for base in pending {
            let (verified, detail) = events_verify(&double, &base, signer.secret()).await;
            if !verified {
                last = detail;
                still.push(base);
            }
        }
        pending = still;
        if pending.is_empty() {
            break;
        }
        assert!(
            waited < LIVE_BOUND && wall.elapsed() < LIVE_BOUND,
            "within 60 seconds, and with nothing restarted, every replica verifies Slack's events \
             signed with the secret now in effect: Slack reaches whichever server answers, so a \
             replica still holding the old secret drops Slack's events for everyone it serves, \
             and an instance admin cannot tell. Let every server pick the committed Slack app up \
             on its own reload, with no restart; still refused by {pending:?}; last: {last}"
        );
        if let Some(r) = &world.eip.replicas {
            r.fake_clock.advance(CLOCK_STEP);
        }
        waited += CLOCK_STEP;
        tokio::time::sleep(POLL).await;
    }
}

/// "every replica has the Slack app <client id> in effect": the app is
/// entered on the page as Priya would, and each replica is then asked at its
/// own address until it names that app, so what the scenario observes after
/// the next change is that change and not a reload still on its way. The
/// secrets key is waited for the same way: Priya cannot enter an app on a
/// replica that has not picked the key up yet.
pub async fn given_replicas_have_saved_app(world: &mut FoundryWorld) {
    on_every_replica(
        world,
        "Priya",
        INSTANCE_INTEGRATIONS,
        "offers the Slack app form",
        |page| slack_form(&page.body).is_some(),
    )
    .await;
    given_saved_app(world).await;
    let named = format!("Slack: set up here · app {CLIENT_ID}");
    on_every_replica(
        world,
        "Priya",
        INSTANCE_INTEGRATIONS,
        "names the Slack app Priya entered",
        |page| eip::text(page).contains(&named),
    )
    .await;
}

/// "within 60 seconds, without a restart, every replica refuses as
/// unauthorised Slack's events signed with <signer>": each replica is asked
/// at its own address, so a replica still holding the removed app cannot hide
/// behind the one that let it go.
pub async fn then_no_replica_verifies(world: &mut FoundryWorld, signer: Signer) {
    let double = eip::slack_double(world);
    let addrs = world
        .eip
        .replicas
        .as_ref()
        .expect("Foundry runs as replicas")
        .replica_addrs();
    let mut pending: Vec<String> = addrs.iter().map(|a| format!("http://{a}")).collect();
    let mut waited = Duration::ZERO;
    let wall = Instant::now();
    let mut last = String::new();
    while !pending.is_empty() {
        let mut still = Vec::new();
        for base in pending {
            let (status, detail) = events_answer(&double, &base, signer.secret()).await;
            if status != reqwest::StatusCode::UNAUTHORIZED {
                last = detail;
                still.push(base);
            }
        }
        pending = still;
        if pending.is_empty() {
            break;
        }
        assert!(
            waited < LIVE_BOUND && wall.elapsed() < LIVE_BOUND,
            "within 60 seconds, and with nothing restarted, every replica refuses Slack's events \
             as unauthorised once the Slack app is removed: a replica still verifying with the \
             removed app's secret keeps acting on messages for an instance whose admin retired \
             Slack, and neither she nor the workspace can tell. Let every server pick the removal \
             up on its own reload, with no restart; still accepted by {pending:?}; last: {last}"
        );
        if let Some(r) = &world.eip.replicas {
            r.fake_clock.advance(CLOCK_STEP);
        }
        waited += CLOCK_STEP;
        tokio::time::sleep(POLL).await;
    }
}

/// "within 60 seconds every replica's history of the route to <dest> lists
/// <key> as delivered" (US-IIS-06 AC 3).
pub async fn then_every_replica_history(world: &mut FoundryWorld, destination: &str, key: &str) {
    let history = eip::open_history(world, "Lena", destination).await;
    answered(&history, "Lena's route history");
    let path = history.path.clone();
    let key = key.to_string();
    on_every_replica(
        world,
        "Lena",
        &path,
        &format!("the history lists {key} delivered"),
        |page| {
            texts_of(&page.body, "[data-delivery]")
                .iter()
                .any(|e| e.contains(&key) && e.contains("Delivered"))
        },
    )
    .await;
}

/// "within 60 seconds Canzan Labs' Slack connection opens on every replica".
pub async fn then_connection_opens_on_every_replica(world: &mut FoundryWorld) {
    let path = format!(
        "{}/routes/new?kind=slack",
        eip::integrations_path(world, "Identity Platform")
    );
    on_every_replica(
        world,
        "Priya",
        &path,
        "the channel picker lists #auth-dev",
        |page| {
            texts_of(&page.body, "select[name=destination] option")
                .iter()
                .any(|o| o.contains("auth-dev"))
        },
    )
    .await;
}

/// "a generate request reaches each replica at the same moment".
pub async fn when_race(world: &mut FoundryWorld) {
    race(world, SECRETS_KEY_DOOR).await;
}

/// One write door posted to both replicas at the same moment, each answer
/// followed on the replica that gave it.
async fn race(world: &mut FoundryWorld, door: &'static str) {
    let addrs = world
        .eip
        .replicas
        .as_ref()
        .expect("Foundry runs as replicas")
        .replica_addrs();
    let email = eip::email_of(world, "Priya");
    let cookie = eip::cookie(world, email.as_deref()).await;
    let csrf = world.eip.csrf.clone();
    let http = eip::http(world);
    let post = |addr: std::net::SocketAddr| {
        let (http, cookie, csrf) = (http.clone(), cookie.clone(), csrf.clone());
        async move {
            let base = format!("http://{addr}");
            let resp = http
                .post(format!("{base}{door}"))
                .header(COOKIE, cookie.clone())
                .form(&[("_csrf", csrf.as_str())])
                .send()
                .await
                .unwrap_or_else(|e| panic!("POST {door}: {e}"));
            let posted = tm::into_answer(door, resp).await;
            match (posted.status.is_redirection(), posted.location.clone()) {
                (true, Some(loc)) => {
                    let path = loc.strip_prefix(&base).unwrap_or(&loc).to_string();
                    let resp = http
                        .get(format!("{base}{path}"))
                        .header(COOKIE, cookie)
                        .send()
                        .await
                        .unwrap_or_else(|e| panic!("follow the answer of {door}: {e}"));
                    tm::into_answer(&path, resp).await
                }
                _ => posted,
            }
        }
    };
    let (a, b) = tokio::join!(post(addrs[0]), post(addrs[1]));
    world.iis.race = vec![a, b];
}

/// "exactly one secrets key is stored, and both requests were answered with it set".
pub async fn then_one_key(world: &mut FoundryWorld) {
    for answer in &world.iis.race {
        let text = eip::text(answer);
        assert!(
            answer.status.is_success()
                && (text.contains("Secrets key generated.") || text.contains("Secrets key: set.")),
            "each generate request is answered with the page's resulting state; {}",
            tm::describe(answer)
        );
    }
    let pool = &world
        .eip
        .replicas
        .as_ref()
        .expect("Foundry runs as replicas")
        .shared_pool;
    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM integration_secrets_key")
        .fetch_one(pool)
        .await
        .unwrap_or_else(|e| panic!("count the stored secrets keys: {e}"));
    assert_eq!(stored, 1, "exactly one secrets key is stored");
}

/// The new Slack route form on `base` lists Canzan Labs' channels: the
/// connection's token opened there (it was used to ask Slack).
async fn connection_opens_at(world: &mut FoundryWorld, base: &str) {
    let path = format!(
        "{base}{}/routes/new?kind=slack",
        eip::integrations_path(world, "Identity Platform")
    );
    let form = eip::get(world, "Priya", &path).await;
    answered(&form, "the new Slack route form");
    let options = texts_of(&form.body, "select[name=destination] option");
    assert!(
        options.iter().any(|o| o.contains("auth-dev")),
        "Canzan Labs' Slack connection opens at {base}: the channel picker lists #auth-dev; {}",
        tm::describe(&form)
    );
}

/// "Canzan Labs' saved Slack connection still opens".
pub async fn then_connection_opens(world: &mut FoundryWorld) {
    let base = eip::base(world);
    connection_opens_at(world, &base).await;
}

/// "Priya connects Canzan Labs to Slack with this Foundry's app": Add to Slack
/// through the product; Slack (the double) exchanges the code only for the
/// client secret of the app in effect (US-IIS-03 AC 4).
pub async fn when_connect(world: &mut FoundryWorld) {
    ensure_double(world).await;
    eip::capture_before(world).await;
    let answer = eip::connect_slack(
        world,
        "Priya",
        Approval::Approve(SlackTeam::named("Canzan Labs")),
    )
    .await;
    world.eip.when_answer = Some(answer);
}

/// "a new Matrix route for Identity Platform no longer reads <words>"
/// (US-IIS-02 AC 2).
pub async fn then_matrix_form_not(world: &mut FoundryWorld, words: &str) {
    let path = format!(
        "{}/routes/new?kind=matrix",
        eip::integrations_path(world, "Identity Platform")
    );
    let form = eip::get(world, "Priya", &path).await;
    answered(&form, "the new Matrix route form");
    assert!(
        !eip::text(&form).contains(words),
        "the new Matrix route form no longer reads {words:?}; {}",
        tm::describe(&form)
    );
}

/// "Add to Slack on Canzan Labs' workspace integrations page sends Priya to
/// Slack's approval for client ID <id>".
pub async fn then_approval_for(world: &mut FoundryWorld, client_id: &str) {
    let double = eip::slack_double(world);
    let start = eip::get(world, "Priya", SLACK_INSTALL).await;
    let to = start.location.clone().unwrap_or_default();
    assert!(
        start.status.is_redirection()
            && to.starts_with(&double.authorize_url())
            && to.contains(&format!("client_id={client_id}")),
        "Add to Slack asks Slack's approval for client ID {client_id}; {}",
        tm::describe(&start)
    );
}

/// "Slack sends its URL verification challenge signed with <signer>".
pub async fn when_challenge(world: &mut FoundryWorld, signer: Signer) {
    let double = eip::slack_double(world);
    let base = eip::base(world);
    let challenge = format!("iis-challenge-{}", uuid::Uuid::new_v4().simple());
    let (status, body) = double
        .post_event(
            &base,
            SLACK_EVENTS,
            &sd::url_verification_envelope(&challenge),
            Some(signer.secret()),
            Duration::ZERO,
        )
        .await;
    world.eip.comment_text = Some(challenge);
    world.eip.when_answer = Some(Answer {
        path: SLACK_EVENTS.into(),
        status,
        content_type: None,
        location: None,
        session: None,
        body,
    });
}

/// "this Foundry still answers that it is ready".
pub async fn then_ready(world: &mut FoundryWorld) {
    let ready = eip::get(world, "a signed-out visitor", "/readyz").await;
    assert!(
        ready.status.is_success(),
        "/readyz answers 200; {}",
        tm::describe(&ready)
    );
}

// ===========================================================================
// Then: the key file
// ===========================================================================

/// "the instance key file is unchanged".
pub fn then_file_unchanged(world: &FoundryWorld) {
    let before = world
        .iis
        .file_before
        .clone()
        .expect("precondition: the key file existed before");
    let now = std::fs::read(key_file(world)).expect("the key file is still there");
    assert_eq!(now, before, "Foundry never rewrites the instance key file");
}

/// The uid this test runs as (the owner of a file it creates).
fn own_uid(dir: &Path) -> u32 {
    use std::os::unix::fs::MetadataExt as _;
    let probe = dir.join(".iis-owner-probe");
    std::fs::write(&probe, b"").expect("write the owner probe");
    let uid = std::fs::metadata(&probe).expect("the probe").uid();
    let _ = std::fs::remove_file(&probe);
    uid
}

/// "the instance key file is readable only by Foundry's user".
pub fn then_file_private(world: &FoundryWorld) {
    use std::os::unix::fs::MetadataExt as _;
    let file = key_file(world);
    let meta =
        std::fs::metadata(&file).unwrap_or_else(|e| panic!("Foundry made {}: {e}", file.display()));
    let dir = world.iis.data_dir.clone().expect("the data directory");
    assert!(meta.is_file(), "{} is a regular file", file.display());
    assert_eq!(meta.mode() & 0o777, 0o600, "the key file's mode is 0600");
    assert_eq!(
        meta.uid(),
        own_uid(&dir),
        "the key file belongs to Foundry's user"
    );
}

/// "exactly one instance key file exists in the shared data directory".
pub fn then_one_key_file(world: &FoundryWorld) {
    let dir = world.iis.data_dir.clone().expect("the data directory");
    let names: Vec<String> = std::fs::read_dir(&dir)
        .expect("read the data directory")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        vec![KEY_FILE.to_string()],
        "exactly one instance key file, and no leftover, in the shared directory"
    );
    let key = std::fs::read_to_string(dir.join(KEY_FILE)).expect("read the key file");
    assert_eq!(
        base64url_decoded_len(key.trim()),
        Some(32),
        "the file holds one 32-byte key"
    );
}

fn base64url_decoded_len(text: &str) -> Option<usize> {
    base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(text.trim_end_matches('='))
        .ok()
        .map(|b| b.len())
}

// ===========================================================================
// Two servers
// ===========================================================================

/// "Priya generates the secrets key on the first server".
pub async fn when_generate_on_first(world: &mut FoundryWorld) {
    eip::capture_before(world).await;
    let answer = choose(world, "Priya", Button::Generate).await;
    world.eip.when_answer = Some(answer);
}

/// "within 60 seconds the second server's instance integrations page reads <words>".
pub async fn then_second_reads(world: &mut FoundryWorld, words: &str) {
    let url = format!("{}{INSTANCE_INTEGRATIONS}", second_base(world));
    let start = Instant::now();
    let mut last = String::new();
    while start.elapsed() < LIVE_BOUND {
        let page = eip::get(world, "Priya", &url).await;
        if page.status.is_success() && seen(world, &page).contains(words) {
            return;
        }
        last = tm::describe(&page);
        tokio::time::sleep(POLL).await;
    }
    panic!("within 60 seconds the second server's page reads {words:?}; last: {last}");
}

/// "the second server's health signals report the secrets key as degraded"
/// (DEVOPS D5, task 8: the reload path updates both alert inputs).
pub async fn then_second_degraded(world: &mut FoundryWorld) {
    let addr = world
        .iis
        .second
        .as_ref()
        .expect("a second Foundry server runs")
        .metrics_addr;
    let s = crate::support::metrics_scrape::scrape_metrics(addr).await;
    assert_eq!(
        s.sum_for("foundry_integration_secrets_degraded"),
        1.0,
        "the second server's degraded gauge reads 1"
    );
    let failures: f64 = s
        .samples_for("probe_failures_total")
        .iter()
        .filter(|m| m.labels.get("probe_name").map(String::as_str) == Some("secrets"))
        .map(|m| m.value)
        .sum();
    assert!(
        failures >= 1.0,
        "the second server counts a secrets probe failure on reload"
    );
}

// ===========================================================================
// Refused starts
// ===========================================================================

/// "Foundry is started with <setting>".
pub async fn when_started_with(world: &mut FoundryWorld, setting: BadStart) {
    ensure_double(world).await;
    configure(world, KeySetting::Operator);
    match setting {
        BadStart::ShortInstanceKey => world.iis.instance_key = Some(SHORT_KEY.into()),
        BadStart::ConflictingNames => world.iis.legacy_key = Some(OTHER_OPERATOR_KEY.into()),
    }
    apply(world);
    eip::start_expecting_refusal(world).await;
}

/// "Foundry refuses to start with a "health.startup.refused" line naming
/// <names>, never the value".
pub fn then_refused(world: &FoundryWorld, refusal: Refusal) {
    let (code, out) = world
        .eip
        .startup
        .clone()
        .expect("the operator started Foundry");
    assert!(
        code.is_some() && code != Some(0),
        "Foundry refuses to start; exit {code:?}"
    );
    assert!(
        out.contains("health.startup.refused"),
        "the refusal is a health.startup.refused line; {out}"
    );
    for name in refusal.names() {
        assert!(out.contains(name), "the refusal names {name}; {out}");
    }
    for value in [SHORT_KEY, OPERATOR_KEY, OTHER_OPERATOR_KEY] {
        assert!(!out.contains(value), "the refusal never prints a key value");
    }
}

// ===========================================================================
// KPI-IIS-G1: nothing shows, logs or stores a key or secret
// ===========================================================================

/// The instance key the scenario's Foundry holds: the operator's, or the
/// Foundry-made file's (read from the scenario's own directory).
fn held_instance_key(world: &FoundryWorld) -> Option<String> {
    if let Some(k) = world.iis.instance_key.clone().filter(|k| !k.is_empty()) {
        return Some(k);
    }
    if let Some(k) = world.iis.legacy_key.clone().filter(|k| !k.is_empty()) {
        return Some(k);
    }
    let file = world.iis.data_dir.as_ref()?.join(KEY_FILE);
    std::fs::read_to_string(file)
        .ok()
        .map(|k| k.trim().to_string())
}

/// Every planted value: the instance keys, the generated secrets key (through
/// the test seam, when one is stored), the Slack secrets and the bot tokens.
async fn planted(world: &FoundryWorld, with_generated: bool) -> Vec<String> {
    let mut values: Vec<String> = [
        OPERATOR_KEY,
        OTHER_OPERATOR_KEY,
        LEGACY_KEY,
        CLIENT_SECRET,
        SIGNING_SECRET,
        OTHER_CLIENT_SECRET,
        OTHER_SIGNING_SECRET,
        // A replaced secret is a secret: a page, log line or row that hands
        // back what a rotation just submitted leaks it exactly as a first
        // entry would.
        ROTATED_SIGNING_SECRET,
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    if let Some(key) = held_instance_key(world) {
        values.push(key);
    }
    if with_generated {
        let instance_key = held_instance_key(world).expect("the instance key Foundry holds");
        let store = tm::pool(world);
        let generated = foundry_app::integrations::secrets_key_seam::generated_secrets_key(
            &store,
            &instance_key,
        )
        .await
        .expect("precondition: a secrets key is stored and opens with the instance key");
        values.push(generated);
    }
    if let Some(double) = &world.eip.slack {
        values.extend(double.issued_tokens());
    }
    values.sort();
    values.dedup();
    values
}

/// `value` as it could sit in a dump or a page: plain, base64 (standard and
/// url-safe, with and without padding) and hex.
fn encodings(value: &str) -> Vec<String> {
    use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
    let bytes = value.as_bytes();
    vec![
        value.to_string(),
        STANDARD.encode(bytes),
        STANDARD_NO_PAD.encode(bytes),
        URL_SAFE.encode(bytes),
        URL_SAFE_NO_PAD.encode(bytes),
        hex::encode(bytes),
    ]
}

/// "the page shows no key and no Slack secret".
pub async fn then_page_shows_nothing_secret(world: &mut FoundryWorld) {
    let answer = answer(world);
    answered(&answer, "Priya");
    for value in planted(world, false).await {
        for form in encodings(&value) {
            assert!(
                !answer.body.contains(&form)
                    && !answer.location.clone().unwrap_or_default().contains(&form),
                "{} shows no key or secret, in any encoding",
                answer.path
            );
        }
    }
}

/// The whole database of the scenario's schema as text, one JSON row per line.
async fn dump(world: &FoundryWorld) -> String {
    let pool = tm::pool(world);
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.tables \
         WHERE table_schema = current_schema() AND table_type = 'BASE TABLE'",
    )
    .fetch_all(&pool)
    .await
    .expect("list the tables");
    let mut out = String::new();
    for table in tables {
        let rows: String = sqlx::query_scalar(&format!(
            "SELECT coalesce(string_agg(row_to_json(t)::text, E'\\n'), '') FROM \"{table}\" t"
        ))
        .fetch_one(&pool)
        .await
        .unwrap_or_else(|e| panic!("read {table}: {e}"));
        out.push_str(&rows);
        out.push('\n');
    }
    out
}

/// "the database's contents are read without the instance key".
pub async fn when_dump(world: &mut FoundryWorld) {
    world.iis.dump = Some(dump(world).await);
}

/// "neither the secrets key, the instance key, the Slack app's secrets nor
/// Canzan Labs' Slack token can be recovered from them": none appears in any
/// encoding, and no key-shaped value in the dump unwraps the stored key.
pub async fn then_dump_opens_nothing(world: &mut FoundryWorld) {
    let dump = world.iis.dump.clone().expect("the When read the database");
    for value in planted(world, true).await {
        for form in encodings(&value) {
            assert!(
                !dump.contains(&form),
                "a database dump holds no key, secret or token, in any encoding"
            );
        }
    }
    // An attacker's best try: every key-shaped value in the dump, offered to
    // the stored wrapped key through the test seam (opening stays inside the
    // integrations module, check-arch integrations-secret-seam).
    let candidates: Vec<String> = dump
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .filter(|t| base64url_decoded_len(t) == Some(32))
        .map(str::to_string)
        .collect();
    let store = tm::pool(world);
    for candidate in candidates {
        let opened =
            foundry_app::integrations::secrets_key_seam::generated_secrets_key(&store, &candidate)
                .await;
        assert!(
            opened.is_none(),
            "no value in the dump unwraps the stored secrets key"
        );
    }
}

/// "everything Foundry shows, logs and stores is searched for the keys and
/// the Slack secrets": every page Priya and Tomás open on the way, as the
/// operator's process serves them.
pub async fn when_sweep(world: &mut FoundryWorld) {
    let project = eip::integrations_path(world, "Identity Platform");
    let pages = [
        INSTANCE_INTEGRATIONS.to_string(),
        INSTANCE_DASHBOARD.to_string(),
        WORKSPACE_INTEGRATIONS.to_string(),
        SLACK_SETUP.to_string(),
        project.clone(),
        format!("{project}/routes/new?kind=slack"),
        format!("{project}/routes/new?kind=matrix"),
    ];
    let mut swept = Vec::new();
    for who in ["Priya", "Tomás"] {
        for path in &pages {
            swept.push(eip::get(world, who, path).await);
        }
    }
    world.iis.swept = swept;
    world.iis.dump = Some(dump(world).await);
}

/// "none of them appears in any page, page source, log line or activity
/// line, and none is stored in plaintext".
pub async fn then_sweep_clean(world: &mut FoundryWorld) {
    let instance = world
        .iis
        .swept
        .first()
        .cloned()
        .expect("the When swept the pages");
    answered(&instance, "Priya's instance integrations page");
    let output = eip::process_output_present(world);
    let dump = world.iis.dump.clone().expect("the When read the database");
    for value in planted(world, true).await {
        for form in encodings(&value) {
            for page in &world.iis.swept {
                assert!(
                    !page.body.contains(&form)
                        && !page.location.clone().unwrap_or_default().contains(&form),
                    "{} shows no key or secret in any encoding (activity lines included)",
                    page.path
                );
            }
            assert!(
                !output.contains(&form),
                "Foundry's log output carries no key or secret, in any encoding"
            );
        }
        assert!(
            !dump.contains(&value),
            "the database holds no key or secret in plaintext"
        );
    }
}

// ===========================================================================
// US-IIS-07: replacing the secrets key (I-23, I-24)
// ===========================================================================

/// The question I-23 asks whatever the count is: read on its own page, with
/// nothing replaced yet.
const REPLACE_QUESTION: &str = "Replace the secrets key?";

/// What this Foundry holds sealed under its secrets key, by the I-22 counting
/// rule: each connection one, the saved Slack app one. The app Foundry's
/// environment sets is no saved credential, which is how a scenario holds a
/// connection and nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedSetup {
    Nothing,
    AppOnly,
    ConnectionOnly,
    ConnectionAndApp,
}

impl SavedSetup {
    pub fn parse(words: &str) -> Self {
        match words.trim() {
            "nothing saved yet" => Self::Nothing,
            "the Slack app Priya entered" => Self::AppOnly,
            "one workspace connection" => Self::ConnectionOnly,
            "one workspace connection and the Slack app Priya entered" => Self::ConnectionAndApp,
            other => panic!("unknown saved setup {other:?}"),
        }
    }
}

/// "this Foundry holds <saved>": the credentials are made through the product,
/// as Priya and a workspace admin make them.
pub async fn given_saved(world: &mut FoundryWorld, setup: SavedSetup) {
    match setup {
        SavedSetup::Nothing => {}
        SavedSetup::AppOnly => given_saved_app(world).await,
        SavedSetup::ConnectionOnly => {
            given_environment_app(world).await;
            given_connected(world).await;
        }
        SavedSetup::ConnectionAndApp => {
            given_saved_app(world).await;
            given_connected(world).await;
        }
    }
}

/// The secrets key stored now, as the integrations test seam reads it (the
/// one reader of a generated key, check-arch `integrations-test-seam`). `None`
/// when no key is stored or the instance key this Foundry holds does not open
/// it.
async fn stored_secrets_key(world: &FoundryWorld) -> Option<String> {
    let instance_key = held_instance_key(world)?;
    let pool = tm::pool(world);
    foundry_app::integrations::secrets_key_seam::generated_secrets_key(&pool, &instance_key).await
}

/// The instance Activity Priya reads now, newest first.
async fn instance_activity(world: &mut FoundryWorld) -> Vec<String> {
    let page = instance_page(world, "Priya").await;
    answered(&page, "Priya's instance integrations page");
    texts_of(&page.body, ACTIVITY)
}

/// The version every replica follows, as each replica's reload polls it.
async fn stored_config_version(world: &FoundryWorld) -> i64 {
    tm::harness(world)
        .app
        .state
        .store
        .config_version()
        .await
        .unwrap_or_else(|e| panic!("read the version every replica follows: {e}"))
}

/// Remember what a reading door may not move and what an apply must: the
/// stored secrets key, the whole Activity list and the version every replica
/// follows.
async fn remember(world: &mut FoundryWorld) {
    world.iis.key_before = stored_secrets_key(world).await;
    world.iis.activity_before = Some(instance_activity(world).await);
    world.iis.version_before = Some(stored_config_version(world).await);
}

/// The replace page as `who` opens it.
async fn replace_page(world: &mut FoundryWorld, who: &str) -> Answer {
    eip::get(world, who, REPLACE_DOOR).await
}

/// "a browser has already opened the replace secrets key page once": a link
/// preview or a prefetch asked for the address, with nobody choosing
/// anything. The stored key and the Activity are remembered first, so the
/// Then reads them against the state before this GET and the next one.
pub async fn given_prefetched_replace(world: &mut FoundryWorld) {
    remember(world).await;
    let page = replace_page(world, "Priya").await;
    let text = eip::text(&page);
    assert!(
        page.status.is_success() && text.contains(REPLACE_QUESTION),
        "precondition: the replace page asks Priya whether to replace the secrets key, and \
         reading it decides nothing; {}",
        tm::describe(&page)
    );
}

/// "Priya opens the replace secrets key page": her browser follows the one
/// redirection a door that decides nothing may answer with, so the page she
/// lands on is read whichever shape the answer takes.
pub async fn when_open_replace(world: &mut FoundryWorld, who: &str) {
    remember(world).await;
    eip::capture_before(world).await;
    let asked = replace_page(world, who).await;
    let answer = if asked.status.is_redirection() {
        eip::follow(world, who, asked).await
    } else {
        asked
    };
    world.eip.when_answer = Some(answer);
}

/// Follow the instance page's own secrets-key control as a click would: a
/// link is opened, a form is submitted.
async fn choose_key_control(world: &mut FoundryWorld, who: &str, button: Button) -> Answer {
    let page = instance_page(world, who).await;
    answered(&page, "the instance integrations page");
    let label = button.copy();
    if let Some(href) = link_hrefs(&page.body, label).first() {
        return eip::get(world, who, href).await;
    }
    let (action, fields) = form_with_button(&page.body, label).unwrap_or_else(|| {
        panic!(
            "{who} finds {label:?} beside the stored secrets key on the instance integrations \
             page: it is the only way she rotates the key of a Foundry she doubts from the \
             browser, and without it rotating it means an operator, a maintenance window and \
             every workspace reconnecting. Offer {label:?} in the page's secrets-key section \
             while the stored key opens; {}",
            tm::describe(&page)
        )
    });
    let posted = eip::post(world, who, &action, &fields, true).await;
    eip::follow(world, who, posted).await
}

/// "Priya chooses "Replace secrets key" on the instance integrations page".
pub async fn when_choose_key_control(world: &mut FoundryWorld, who: &str, button: Button) {
    remember(world).await;
    eip::capture_before(world).await;
    let answer = choose_key_control(world, who, button).await;
    world.eip.when_answer = Some(answer);
}

/// Submit the replace page's own control, as a click would, and follow it.
async fn choose_on_replace_page(world: &mut FoundryWorld, who: &str, button: Button) -> Answer {
    let page = replace_page(world, who).await;
    answered(&page, "the replace secrets key page");
    let (action, fields) = form_with_button(&page.body, button.copy()).unwrap_or_else(|| {
        panic!(
            "{who} finds {:?} on the replace page, the one control that carries the replacement \
             out: without it she has read what a replacement seals again and has no way to make \
             it. Offer the control on the replace page, posting the replace door; {}",
            button.copy(),
            tm::describe(&page)
        )
    });
    let posted = eip::post(world, who, &action, &fields, true).await;
    eip::follow(world, who, posted).await
}

/// "Priya chooses "Replace secrets key" on the replace secrets key page".
pub async fn when_choose_on_replace_page(world: &mut FoundryWorld, who: &str, button: Button) {
    remember(world).await;
    eip::capture_before(world).await;
    let answer = choose_on_replace_page(world, who, button).await;
    world.eip.when_answer = Some(answer);
}

/// "<who> is on the replace secrets key page": the question is asked at its
/// own address, so Priya can read it, leave it and come back to it, and a
/// reload of it re-posts nothing.
pub fn then_on_replace_page(world: &FoundryWorld, who: &str) {
    let answer = answer(world);
    assert!(
        answer.status.is_success() && answer.path.split('?').next() == Some(REPLACE_DOOR),
        "{who} reads what a replacement seals again on the replace page at its own address: \
         answered anywhere else she either replaces the key without being asked, or has no \
         address to come back to. Answer the Replace secrets key control with the replace page; \
         {}",
        tm::describe(&answer)
    );
}

/// "the stored secrets key and the Activity are as they were": the reading
/// door moved neither. The key is read through the test seam, so a page that
/// shows no key id cannot hide a replacement; the Activity is read as the
/// whole list, so an extra line shows up here.
pub async fn then_nothing_replaced(world: &mut FoundryWorld) {
    let key_before = world.iis.key_before.clone();
    let activity_before = world
        .iis
        .activity_before
        .clone()
        .expect("the When remembered the stored key and the Activity");
    let key_now = stored_secrets_key(world).await;
    assert_eq!(
        key_now, key_before,
        "the secrets key this Foundry has stored is the one it had: reading a page - a prefetch \
         and a link preview read it too - is not choosing, and a key replaced by a GET re-seals \
         every credential behind the admin's back, bumping the version every replica follows. \
         Make the replace page a reading door and replace the key only in the POST"
    );
    let activity_now = instance_activity(world).await;
    assert_eq!(
        activity_now, activity_before,
        "the instance Activity reads exactly the lines it read before: a line recorded by a page \
         Priya only opened tells every later reader that this Foundry's key was replaced when it \
         was not. Record the replacement only where it commits"
    );
    let version_before = world
        .iis
        .version_before
        .expect("the When remembered the version every replica follows");
    let version_now = stored_config_version(world).await;
    assert_eq!(
        version_now, version_before,
        "the version every replica follows is the one it was: a page Priya only opened - a \
         prefetch and a link preview open it too - that bumps it makes every server of this \
         Foundry rebuild its integrations for a change nobody made. Bump the version only where \
         the change commits"
    );
}

/// "the stored secrets key is a new one": the replacement really happened,
/// read through the test seam. Without it, a page reading I-24 proves nothing
/// but its own words.
pub async fn then_key_replaced(world: &mut FoundryWorld) {
    let before = world
        .iis
        .key_before
        .clone()
        .expect("the When remembered the stored key");
    let now = stored_secrets_key(world)
        .await
        .expect("this Foundry has a stored secrets key its instance key opens");
    assert_ne!(
        now, before,
        "this Foundry has stored a different secrets key: the page may read that the credentials \
         are sealed under a new key while the old one is still the stored one, which leaves Priya \
         believing she rotated a key she doubts. Generate a new key and seal every saved \
         credential under it in the apply"
    );
}

/// "a replace request reaches each replica at the same moment".
pub async fn when_replace_race(world: &mut FoundryWorld) {
    remember(world).await;
    race(world, REPLACE_DOOR).await;
}

/// "the secrets key was replaced once, and both requests were answered with
/// it in effect": the compare-and-set loser changed nothing - one stored key,
/// one recorded replacement, and a page in front of both admins.
pub async fn then_replaced_once(world: &mut FoundryWorld) {
    for answer in world.iis.race.clone() {
        let text = eip::text(&answer);
        assert!(
            answer.status.is_success() && text.contains("Secrets key: set."),
            "each replace request is answered with the page's resulting state, whichever of the \
             two replaced the key: the one that lost the race has nothing to report and must not \
             answer an error or a dead end; {}",
            tm::describe(&answer)
        );
    }
    let pool = &world
        .eip
        .replicas
        .as_ref()
        .expect("Foundry runs as replicas")
        .shared_pool;
    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM integration_secrets_key")
        .fetch_one(pool)
        .await
        .unwrap_or_else(|e| panic!("count the stored secrets keys: {e}"));
    assert_eq!(
        stored, 1,
        "exactly one secrets key is stored: a second row is a second authority over what opens \
         the credentials of this Foundry, and nothing can safely decide which one to drop. Store \
         the replacement over the one row, under the instance lock"
    );
    then_key_replaced(world).await;
    let lines = instance_activity(world).await;
    let replacements = lines
        .iter()
        .filter(|l| l.contains("replaced the secrets key"))
        .count();
    assert_eq!(
        replacements, 1,
        "the Activity records one replacement, not two: both requests were in flight at the same \
         moment, and only one of them replaced the key. Check the stored key id inside the \
         write and roll the loser back; it lists {lines:?}"
    );
}

/// "the new secrets key appears nowhere Priya reads": the key a replacement
/// generated is swept exactly as the first one is (KPI-IIS-G1), through the
/// pages that could carry it.
pub async fn then_new_key_never_shown(world: &mut FoundryWorld) {
    let mut read = Vec::new();
    for path in [INSTANCE_INTEGRATIONS, REPLACE_DOOR, WORKSPACE_INTEGRATIONS] {
        read.push(eip::get(world, "Priya", path).await);
    }
    for value in planted(world, true).await {
        for form in encodings(&value) {
            for page in &read {
                assert!(
                    !page.body.contains(&form)
                        && !page.location.clone().unwrap_or_default().contains(&form),
                    "{} shows no key or secret, in any encoding: the key a replacement made is a \
                     secret exactly as the first one is, and a page that hands it back makes the \
                     rotation worthless. Keep it in the database, sealed, and never render it",
                    page.path
                );
            }
        }
    }
}

/// "Priya has replaced the secrets key" (from the replace page, as she would).
pub async fn given_replaced_key(world: &mut FoundryWorld) {
    remember(world).await;
    let answer = choose_on_replace_page(world, "Priya", Button::Replace).await;
    assert!(
        eip::text(&answer).contains("Replaced."),
        "precondition: Priya replaced this Foundry's secrets key from the replace page; {}",
        tm::describe(&answer)
    );
}

/// "every replica has this Foundry's secrets key in effect": each replica is
/// asked at its own address until its page reads the stored key, so what the
/// scenario does next is that change and not a reload still on its way (as
/// the saved-app precondition waits above).
pub async fn given_replicas_have_the_key(world: &mut FoundryWorld) {
    on_every_replica(
        world,
        "Priya",
        INSTANCE_INTEGRATIONS,
        "reads the stored secrets key",
        |page| eip::text(page).contains("Secrets key: set."),
    )
    .await;
}

/// "Priya reloads the page she landed on": her browser asks for the address
/// in front of her again, query and all - not the bare path, which is a
/// different request and would hide a notice carried in the address.
pub async fn when_reload_landed(world: &mut FoundryWorld, who: &str) {
    let landed = answer(world).path.clone();
    assert!(
        landed.starts_with('/'),
        "precondition: the When before this one left {who} on a page of this Foundry; she landed \
         on {landed:?}"
    );
    world.iis.landed = Some(landed.clone());
    eip::when_open(world, who, &landed).await;
}

/// "the address Priya landed on carries no notice": the address itself says
/// nothing about what just happened.
pub fn then_landing_address_plain(world: &FoundryWorld) {
    let landed = answer(world).path.clone();
    assert!(
        !landed.contains('?'),
        "the address Priya lands on is the page's own, with nothing appended: a notice carried in \
         the address is read again by every reload, every bookmark and every shared link, so she \
         is told the key was replaced each time she comes back, and a link anyone sends claims a \
         replacement that never happened. Redirect to the page itself and let the notice wait \
         once in her session; she landed on {landed:?}"
    );
}

// ===========================================================================
// US-IIS-07: starting over with a new secrets key (I-26's offer, I-28, I-28a)
// ===========================================================================

/// The question I-28 asks whatever the count is: read on its own page, with
/// nothing discarded yet.
const START_OVER_QUESTION: &str = "Start over with a new secrets key?";
/// The cadence a running Foundry server speaks at: its own reload records
/// what it opens once every beat interval, 10 s, whatever that server's
/// integrations reload is set to. Stated once here, as every other duration of
/// the gate is derived from it.
const BEAT_INTERVAL: Duration = Duration::from_secs(10);
/// The envelope every server of one Foundry keeps its integrations reload
/// inside, 20 s: above it this feature's sixty-second figure is lost anyway.
const RELOAD_ENVELOPE: Duration = Duration::from_secs(20);
/// How long what a server last said about opening the stored secrets key still
/// counts as current: two beat intervals plus that envelope. The longest gap a
/// server inside the envelope can leave between two of its words is one beat
/// interval plus its own reload, so this covers every mix of settings with a
/// whole beat interval to spare - and it is the same length whatever the
/// reading server's own reload is.
const LIVE_WINDOW: Duration =
    Duration::from_secs(2 * BEAT_INTERVAL.as_secs() + RELOAD_ENVELOPE.as_secs());
/// How long a running server is quiet when it is read between two of its
/// words: half that window, so it is well past the gap between its words and
/// well inside the time it still counts as running.
const QUIET_BETWEEN_WORDS: Duration = Duration::from_secs(LIVE_WINDOW.as_secs() / 2);
const _: () = assert!(
    QUIET_BETWEEN_WORDS.as_secs() > BEAT_INTERVAL.as_secs()
        && QUIET_BETWEEN_WORDS.as_secs() < LIVE_WINDOW.as_secs(),
    "a server read between two of its words is quiet longer than the gap between them and less \
     than the time it counts as running for"
);
/// Long enough on a server's own clock that its reload beats its state row
/// again - half a beat interval past that cadence - so what it last said about
/// opening the stored secrets key is what it says now.
const BEAT_WAIT: Duration = Duration::from_secs(BEAT_INTERVAL.as_secs() * 3 / 2);
/// The minute of a "a minute passes" step.
const A_MINUTE: Duration = Duration::from_secs(60);
/// How many beats recorded at `at` or later this scenario's running Foundry
/// servers have between them, counting only the ones that say they open the
/// stored secrets key when `openers_only`.
async fn beats_recorded(world: &FoundryWorld, at: time::OffsetDateTime, openers_only: bool) -> i64 {
    let sql = match openers_only {
        true => {
            "SELECT count(*) FROM integration_replica_states \
                 WHERE beat_at >= $1 AND opens_secrets_key"
        }
        false => "SELECT count(*) FROM integration_replica_states WHERE beat_at >= $1",
    };
    sqlx::query_scalar(sql)
        .bind(at)
        .fetch_one(&tm::pool(world))
        .await
        .unwrap_or_else(|e| panic!("read the states this Foundry's servers record: {e}"))
}

/// Wait, bounded as every other replica wait is, until `want` beats recorded
/// at `at` or later are in the database. The gate reads exactly those rows, so
/// the scenario goes on with the state the page will judge instead of a wait
/// that may be too short: a beat still on its way reads as a server that
/// never opened the key, which is the very answer these scenarios are RED
/// for.
async fn await_beats(
    world: &FoundryWorld,
    at: time::OffsetDateTime,
    want: i64,
    openers_only: bool,
) {
    let wall = Instant::now();
    loop {
        let recorded = beats_recorded(world, at, openers_only).await;
        if recorded >= want {
            return;
        }
        assert!(
            wall.elapsed() < LIVE_BOUND,
            "precondition: {want} Foundry server(s){} recorded their own state at {at} or later, \
             so what this Foundry reads about another server opening the secrets key is current; \
             {recorded} had",
            if openers_only {
                " opening the stored secrets key"
            } else {
                ""
            }
        );
        tokio::time::sleep(POLL).await;
    }
}

/// The start over page as `who` opens it.
async fn start_over_page(world: &mut FoundryWorld, who: &str) -> Answer {
    eip::get(world, who, START_OVER_DOOR).await
}

/// "Priya opens the start over page": as the replace page is opened, the one
/// redirection a door that decides nothing may answer with is followed.
pub async fn when_open_start_over(world: &mut FoundryWorld, who: &str) {
    remember(world).await;
    eip::capture_before(world).await;
    let asked = start_over_page(world, who).await;
    let answer = if asked.status.is_redirection() {
        eip::follow(world, who, asked).await
    } else {
        asked
    };
    world.eip.when_answer = Some(answer);
}

/// "<who> is on the start over page": the cost is stated at its own address,
/// so Priya can read it, leave it and come back to it, and a reload of it
/// discards nothing.
pub fn then_on_start_over_page(world: &FoundryWorld, who: &str) {
    let answer = answer(world);
    assert!(
        answer.status.is_success()
            && answer.path.split('?').next() == Some(START_OVER_DOOR)
            && eip::text(&answer).contains(START_OVER_QUESTION),
        "{who} reads what starting over discards on its own page: answered anywhere else she \
         either starts over without being asked - every workspace reconnecting and the Slack app \
         entered again, with no way back - or has no address to come back to while she looks for \
         the instance key once more. Answer the Start over control with the start over page; {}",
        tm::describe(&answer)
    );
}

/// "<who> is offered a | no way to <button>": the page in front of them
/// carries that way on, whether it reads as a link or as a control - a link
/// styled as a button counts, because Priya clicks either, and the page's own
/// secrets-key controls are links.
pub fn then_way_to(world: &FoundryWorld, who: &str, button: Button, offer: Offer) {
    let answer = answer(world);
    answered(&answer, who);
    let offered = clickable_texts(&answer.body)
        .iter()
        .any(|t| t == button.copy());
    assert_eq!(
        offered,
        offer.0,
        "{who} is {}offered a way to {:?} on this page: each way out belongs to exactly one state \
         of the stored secrets key - replacing it while it opens, starting over while it does not \
         and no running server opens it - and a way out offered in the wrong state either \
         re-seals nothing it can read or discards credentials a live server is still serving \
         with. Offer it where its own state holds, and nowhere else; {}",
        if offer.0 { "" } else { "not " },
        button.copy(),
        tm::describe(&answer)
    );
}

/// "the start over page asks <who> to type the <field> before <button>": the
/// control that carries the start over out sits in a form that asks for a
/// field of its own, so the credentials cannot be discarded by a click alone
/// (I-28a). The field is read by the words beside it, as Priya reads it.
pub fn then_typed_confirmation(world: &FoundryWorld, who: &str, field: &str, button: &str) {
    let answer = answer(world);
    answered(&answer, who);
    let doc = parse(&answer.body);
    let buttons = scraper::Selector::parse("button, input[type=submit]").expect("selector");
    let labels = scraper::Selector::parse("label").expect("selector");
    let inputs = scraper::Selector::parse("input[name], textarea[name]").expect("selector");
    let asks = select_all(&doc, "form").into_iter().any(|form| {
        let carries = form.select(&buttons).any(|b| {
            let text = b.text().collect::<String>();
            text.trim() == button || b.value().attr("value") == Some(button)
        });
        let labelled = form
            .select(&labels)
            .any(|l| l.text().collect::<String>().trim() == field);
        let typed = form.select(&inputs).any(|i| {
            i.value().attr("type").unwrap_or("text") != "hidden"
                && i.value().attr("name").is_some_and(|n| !n.is_empty())
        });
        carries && labelled && typed
    });
    assert!(
        asks,
        "{who} is asked to type {field:?} in the same form as {button:?}: the gate can only see \
         servers that beat their state, so a Foundry server of an earlier release is still a \
         server she alone can rule out, and a confirm she can reach with one click rules out \
         nothing. Put a {field:?} field she fills in beside the control; {}",
        tm::describe(&answer)
    );
}

/// "a second Foundry server on this database still opens the stored secrets
/// key": another server of this Foundry, on the same database, holding the
/// instance key the stored secrets key was sealed with. It is reached only at
/// its own address - Priya keeps reading the server she opened the page on -
/// and its own reload records what it opens, which is the only way one server
/// learns that another is still running.
pub async fn given_other_server_opens_key(world: &mut FoundryWorld) {
    let page = instance_page(world, "Priya").await;
    assert!(
        page.status.is_success() && eip::text(&page).contains("Secrets key: set."),
        "precondition: the stored secrets key opens here before a second server joins this \
         database, so the second one holds the key this scenario makes this server lose; {}",
        tm::describe(&page)
    );
    let now = {
        use foundry_app::Clock as _;
        tm::harness(world).fake_clock.now()
    };
    let other = MultiReplicaHarness::spawn_sharing_schema_with_time(
        1,
        tm::harness(world),
        now,
        ReplicaTime::Frozen,
    )
    .await;
    // It boots with this scenario's settings, as every instance does: `boot`
    // installs them on whatever replicas the world holds, so the second
    // server is parked there for that one call and taken out again, leaving
    // every request of this scenario on the server Priya opened.
    world.eip.replicas = Some(other);
    boot(world).await;
    let base = {
        let addrs = world
            .eip
            .replicas
            .as_ref()
            .expect("the second server runs")
            .replica_addrs();
        format!("http://{}", addrs[0])
    };
    let wall = Instant::now();
    loop {
        let page = eip::get(world, "Priya", &format!("{base}{INSTANCE_INTEGRATIONS}")).await;
        if page.status.is_success() && eip::text(&page).contains("Secrets key: set.") {
            break;
        }
        assert!(
            wall.elapsed() < LIVE_BOUND,
            "precondition: the second server opens the stored secrets key at its own address; {}",
            tm::describe(&page)
        );
        tokio::time::sleep(POLL).await;
    }
    // Its own clock moves past the beat interval, so its reload records that
    // it opens the stored key: a server that has not beaten yet is a server
    // no gate can see. The step goes on when that record is there, not when a
    // wait runs out.
    let beaten_at = match &world.eip.replicas {
        Some(other) => {
            other.fake_clock.advance(BEAT_WAIT);
            other.now()
        }
        None => panic!("the second server runs"),
    };
    await_beats(world, beaten_at, 1, true).await;
    world.iis.other_server = world.eip.replicas.take();
    world.iis.other_server_running = true;
}

/// "that second Foundry server has stopped": the pod is gone, so it beats
/// nothing more; what it last said about opening the stored secrets key stays
/// in the database and ages.
pub async fn given_other_server_stopped(world: &mut FoundryWorld) {
    let other = world
        .iis
        .other_server
        .as_mut()
        .expect("a second Foundry server runs");
    other.stop_replica(0);
    world.iis.other_server_running = false;
}

/// The words I-21 carries, whether a key was generated, moved with nothing
/// saved, or made by starting over.
const GENERATED_NOTICE: &str = "Secrets key generated.";
/// The text I-28a asks Priya to type, exactly as the copy spells it.
pub const CONFIRMATION: &str = "START OVER";

/// A form Priya fills in: where it posts, what it carries already, and the
/// names of the fields she types in. The Confirmation field is the page's own,
/// so a scenario types what she types and never spells how the page names it.
struct TypedForm {
    action: String,
    fields: Vec<(String, String)>,
    typed: Vec<String>,
}

/// The form on `body` with a button reading `label`, as Priya fills it in.
fn typed_form(body: &str, label: &str) -> Option<TypedForm> {
    let (action, hidden) = form_with_button(body, label)?;
    let doc = parse(body);
    let buttons = scraper::Selector::parse("button, input[type=submit]").expect("selector");
    let inputs = scraper::Selector::parse("input[name], textarea[name]").expect("selector");
    let typed = select_all(&doc, "form").into_iter().find_map(|form| {
        let carries = form.select(&buttons).any(|b| {
            let text = b.text().collect::<String>();
            text.trim() == label || b.value().attr("value") == Some(label)
        });
        carries.then(|| {
            form.select(&inputs)
                .filter(|i| i.value().attr("type").unwrap_or("text") != "hidden")
                .filter_map(|i| i.value().attr("name").map(str::to_string))
                .filter(|n| !n.is_empty())
                .collect::<Vec<String>>()
        })
    })?;
    Some(TypedForm {
        action,
        fields: hidden,
        typed,
    })
}

/// Submit the start over page's form with `typed` in the field it asks Priya
/// to fill in, as her click does. The page she is already on is the one she
/// posts: a form she read while starting over was offered is posted exactly as
/// she left it, which is how a server speaking again between her reading and
/// her confirming is observed at all.
async fn choose_on_start_over_page(world: &mut FoundryWorld, who: &str, typed: &str) -> Answer {
    let held = answer(world);
    let page =
        match held.status.is_success() && held.path.split('?').next() == Some(START_OVER_DOOR) {
            true => held,
            false => {
                let asked = start_over_page(world, who).await;
                answered(&asked, "the start over page");
                asked
            }
        };
    let label = Button::StartOver.copy();
    let TypedForm {
        action,
        mut fields,
        typed: names,
    } = typed_form(&page.body, label).unwrap_or_else(|| {
        panic!(
            "{who} finds {label:?} on the start over page beside the field it asks her to fill \
             in, the one control that carries the start over out: without it she has read what \
             starting over discards and has no way to make it, and a lost instance key with no \
             backup stays a dead end. Offer the control on the start over page, posting the start \
             over door with her Confirmation; {}",
            tm::describe(&page)
        )
    });
    assert!(
        !names.is_empty(),
        "{who} types her Confirmation in the same form as {label:?}: a control that discards \
         every credential this Foundry cannot open on one click rules out no Foundry server of an \
         earlier release, which is the one thing the gate cannot see. Ask for the Confirmation \
         field in that form (I-28a); {}",
        tm::describe(&page)
    );
    fields.retain(|(n, _)| !names.contains(n));
    fields.extend(names.into_iter().map(|n| (n, typed.to_string())));
    let posted = eip::post(world, who, &action, &fields, true).await;
    match posted.status.is_redirection() {
        true => eip::follow(world, who, posted).await,
        false => posted,
    }
}

/// "Priya types "<typed>" and chooses "Start over" on the start over page".
pub async fn when_type_and_start_over(world: &mut FoundryWorld, who: &str, typed: &str) {
    remember(world).await;
    eip::capture_before(world).await;
    let answer = choose_on_start_over_page(world, who, typed).await;
    world.eip.when_answer = Some(answer);
}

/// "Priya has started over with a new secrets key" (from the start over page,
/// typing what it asks for, as she would).
pub async fn given_started_over(world: &mut FoundryWorld) {
    remember(world).await;
    let answer = choose_on_start_over_page(world, "Priya", CONFIRMATION).await;
    assert!(
        eip::text(&answer).contains(GENERATED_NOTICE),
        "precondition: Priya started over with a new secrets key from the start over page; {}",
        tm::describe(&answer)
    );
}

/// "the stored secrets key is one this Foundry opens": the start over really
/// made a key, and the stored key check names that same key - the seam reads
/// the key only when it does. Without it, a page reading I-21 proves nothing
/// but its own words.
pub async fn then_key_started_over(world: &mut FoundryWorld) {
    let before = world.iis.key_before.clone();
    let now = stored_secrets_key(world).await;
    assert!(
        now.is_some() && now != before,
        "this Foundry has stored a secrets key its own instance key opens, and the stored key \
         check names that key: the page may read that a key was generated while the key this \
         Foundry cannot open is still the stored one, which leaves Priya with the dead end she \
         started over to get out of - and a check naming another key leaves every later credential \
         sealed under a key nothing opens. Generate the key, store it wrapped under the instance \
         key this server holds, and store its check with it in the same write"
    );
}

/// "Canzan Labs' workspace integrations page reads no connection as
/// connected": every credential this Foundry could not open is gone, so no
/// connection may still read as connected - a page that says Slack is
/// connected sends its workspace admin nowhere, because nothing can post with
/// a credential that was discarded.
pub async fn then_no_connection_connected(world: &mut FoundryWorld) {
    let page = eip::get(world, "Priya", WORKSPACE_INTEGRATIONS).await;
    answered(&page, "Canzan Labs' workspace integrations page");
    let seen = seen(world, &page);
    for words in ["Connected to ", "Connected as "] {
        assert!(
            !seen.contains(words),
            "Canzan Labs' workspace integrations page reads no connection as {words:?}: the \
             credential of a discarded connection is gone, so a line still reading it connected \
             tells its workspace admin that issues are reaching a channel nothing can post to, \
             and nobody reconnects. Leave a discarded connection reading as one to set up again; {}",
            tm::describe(&page)
        );
    }
}

/// "that second Foundry server has said nothing for a minute": a minute passes
/// for this Foundry while that server's own clock stands still, so what it
/// last said about opening the stored secrets key is a minute old though it is
/// still running - the state in which starting over is offered, and in which
/// that server can still speak again.
pub async fn given_other_server_quiet_for_a_minute(world: &mut FoundryWorld) {
    assert!(
        world.iis.other_server_running,
        "precondition: a second Foundry server of this database is running"
    );
    tm::harness(world).fake_clock.advance(A_MINUTE);
}

/// "that second Foundry server has been quiet longer than the gap between its
/// words, and not long enough to be gone": what that server says is brought up
/// to this Foundry's reading of the time, and then this Foundry alone moves on
/// half the time such a word counts as current for. So the server is still
/// running and still opening the stored secrets key, read in the quiet between
/// two of its words - the one state a Foundry that measures the quiet against
/// its own reload instead of the cadence of the server it judges reads as a
/// server that is gone.
pub async fn given_other_server_quiet_between_words(world: &mut FoundryWorld) {
    use foundry_app::Clock as _;
    assert!(
        world.iis.other_server_running,
        "precondition: a second Foundry server of this database is running, so the quiet this \
         step makes is the quiet between two of its words and not a server that has stopped"
    );
    let now = tm::harness(world).fake_clock.now();
    let spoke_at = match &world.iis.other_server {
        Some(other) => {
            let theirs = other.now();
            if now > theirs {
                other.fake_clock.advance((now - theirs).unsigned_abs());
            }
            other.now()
        }
        None => panic!("a second Foundry server of this database is running"),
    };
    await_beats(world, spoke_at, 1, true).await;
    // Only this Foundry moves on, so that word ages by exactly that much while
    // the server that said it keeps running and keeps the credentials open.
    let reading_now = tm::harness(world).fake_clock.now();
    let read_at = spoke_at + QUIET_BETWEEN_WORDS;
    if read_at > reading_now {
        tm::harness(world)
            .fake_clock
            .advance((read_at - reading_now).unsigned_abs());
    }
}

/// "that second Foundry server says again that it opens the stored secrets
/// key": its clock catches up with this Foundry's, so its own reload records
/// again that it opens the stored key. The step goes on when that record is
/// there, not when a wait runs out.
pub async fn when_other_server_speaks_again(world: &mut FoundryWorld) {
    use foundry_app::Clock as _;
    let now = tm::harness(world).fake_clock.now();
    let beaten_at = match &world.iis.other_server {
        Some(other) => {
            let theirs = other.now();
            if now > theirs {
                other.fake_clock.advance((now - theirs).unsigned_abs());
            }
            other.now()
        }
        None => panic!("a second Foundry server of this database is running"),
    };
    await_beats(world, beaten_at, 1, true).await;
}

/// "a minute passes": every Foundry server still running moves a minute on
/// and beats its own state again at that time; a stopped one never beats
/// again, so what it last said about opening the stored secrets key becomes a
/// minute old. Nothing else of this Foundry changes.
pub async fn given_a_minute_passes(world: &mut FoundryWorld) {
    use foundry_app::Clock as _;
    tm::harness(world).fake_clock.advance(A_MINUTE);
    let now = tm::harness(world).fake_clock.now();
    // Running servers keep their clocks together with this one's, so a beat
    // of theirs is as recent as this server's own reading of the time.
    for harness in [world.iis.other_server.as_ref(), world.eip.replicas.as_ref()]
        .into_iter()
        .flatten()
    {
        let theirs = harness.now();
        if now > theirs {
            harness.fake_clock.advance((now - theirs).unsigned_abs());
        }
    }
    // A second server still running records that it still opens the stored key
    // at the new time before the scenario reads the page, so the page is read
    // against a current word and never against one still on its way. A server
    // that has stopped records nothing more, which is exactly what makes its
    // last word a minute old, so there is nothing to wait for then.
    if world.iis.other_server_running {
        await_beats(world, now, 1, true).await;
    }
}
