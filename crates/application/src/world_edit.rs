//! The same request document powers single commands and multi-user scenario patches.
pub use orbit_engine::world_edit::WorldEdit;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldScenario {
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<crate::UniversePolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<orbit_engine::Ruleset>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub retained_rules: Vec<orbit_engine::Ruleset>,
    pub edits: Vec<WorldEdit>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScenarioMode {
    Create,
    Patch,
    Replace,
}
impl WorldScenario {
    /// Old receipts may predate both required fields. Check new decisions only after replay.
    pub fn validate_ban_decisions(&self, mode: ScenarioMode) -> Result<(), String> {
        for (index, edit) in self
            .edits
            .iter()
            .enumerate()
            .filter(|(_, e)| e.op.eq_ignore_ascii_case("ban"))
        {
            edit.ban_reason()
                .map_err(|e| format!("edits[{index}]: {e}"))?;
            // World creation/replacement can restore an active ban of unknown category.
            if mode == ScenarioMode::Patch && edit.category.is_none() {
                return Err(format!("edits[{index}]: ban requires a category"));
            }
        }
        Ok(())
    }
}
pub type WorldEditError = Box<dyn std::error::Error + Send + Sync>;
