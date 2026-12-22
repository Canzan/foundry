//! The owner door's form (WO d6).

use serde::Deserialize;

/// The owner door's one field, beside the double-submit `_csrf` the
/// surrounding `csrf_middleware` checks.
#[derive(Deserialize)]
pub struct OwnerForm {
    /// Absent, blank or unreadable: nobody is named (a 409, nothing written).
    user_id: Option<String>,
}

impl OwnerForm {
    /// The person this submission names, when it names one at all.
    pub(super) fn target(&self) -> Option<uuid::Uuid> {
        let raw = self.user_id.as_deref().map(str::trim).unwrap_or("");
        uuid::Uuid::parse_str(raw).ok()
    }
}
