//! `foundry integrations secrets-key create`: the instance page's Generate
//! and Move.

use super::boot;
use crate::integrations::handlers::secrets_key::KeyOffer;
use crate::integrations::keys::plan_generate;
use crate::integrations::sealed_slot;
use crate::integrations::store_capabilities::{
    InstanceKeyWrites, ResealRefused, StoreCapabilities,
};
use foundry_store::integrations::SecretsKeyOutcome;
use foundry_store::Store;
use std::sync::Arc;
use time::OffsetDateTime;
use uuid::Uuid;

/// Generate the instance's secrets key, or move its stored credentials under
/// one, as the instance page's Generate and Move do: the door the key mode
/// offers, then the write in one transaction. Only an instance administrator.
pub(super) async fn secrets_key_create(store: &Arc<Store>, actor: Uuid, name: &str) -> i32 {
    match store.is_instance_admin(actor).await {
        Ok(true) => {}
        Ok(false) => {
            eprintln!("{name}: only an instance administrator can change the secrets key");
            return 2;
        }
        Err(err) => {
            eprintln!("{name}: could not check instance administrator status: {err}");
            return 3;
        }
    }
    let integrations = match boot(store.clone()).await {
        Ok(integrations) => integrations,
        Err(code) => return code,
    };
    let mode = integrations.key_mode();
    let degraded = integrations.secrets_check().degraded();
    let offered =
        KeyOffer::Generate.applies(mode, degraded) || KeyOffer::Move.applies(mode, degraded);
    if !offered {
        println!("secrets-key: nothing to do, a secrets key is already in use");
        println!("key-mode: {mode:?}");
        println!("status: OK");
        return 0;
    }
    let settings = integrations.settings();
    let Some(instance) = settings.secrets.as_ref() else {
        eprintln!("{name}: no instance key is set; set FOUNDRY_INSTANCE_KEY first");
        return 4;
    };
    let Some(plan) = plan_generate(instance, settings.key_wrapper(), Some(actor)) else {
        eprintln!("{name}: could not generate the secrets key");
        return 3;
    };
    let reseal = |slot, sealed: &[u8]| {
        plan.reseal(instance, &sealed_slot(slot), sealed)
            .map(Some)
            .ok_or(ResealRefused)
    };
    let writes = StoreCapabilities::new(store.clone());
    let outcome = writes
        .store_secrets_key(&plan.key, &plan.canary, OffsetDateTime::now_utc(), &reseal)
        .await;
    match outcome {
        Ok(SecretsKeyOutcome::Stored { resealed, version }) => {
            println!("secrets-key: stored");
            println!("resealed: {resealed}");
            println!("version: {version}");
            println!("status: OK");
            0
        }
        Ok(SecretsKeyOutcome::AlreadyStored { key_id }) => {
            println!("secrets-key: already stored");
            println!("key-id: {key_id}");
            println!("status: OK");
            0
        }
        Ok(SecretsKeyOutcome::Refused(ResealRefused)) => {
            eprintln!("{name}: a stored credential could not be re-sealed; nothing changed");
            4
        }
        Err(err) => {
            eprintln!("{name}: {err}");
            3
        }
    }
}
