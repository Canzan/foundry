//! Why an integration use-case refused (K-19, DD-2).

use foundry_store::StoreError;

#[derive(Debug, thiserror::Error)]
pub enum IntegrationError {
    /// No right, or nothing there: the uniform 404.
    #[error("not found")]
    NotFound,
    /// The workspace's connection of this kind (`slack`, `matrix`) is saved,
    /// but this Foundry cannot read it (DD-2): K-19, nothing written.
    #[error("the {0} connection cannot be read")]
    Unavailable(String),
    #[error(transparent)]
    Store(#[from] StoreError),
}
