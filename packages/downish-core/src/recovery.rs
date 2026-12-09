use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::history::History;
use crate::markdown::parse_markdown;
use crate::tabs::{EditorMode, Tab, TabWorkspace};

const RECOVERY_HISTORY_DEPTH: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryTab {
    pub path: Option<PathBuf>,
    pub source_text: String,
    pub saved_snapshot: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryState {
    pub tabs: Vec<RecoveryTab>,
    pub active_index: usize,
}

pub fn capture_recovery(workspace: &TabWorkspace) -> Option<RecoveryState> {
    workspace.first_dirty_tab()?;

    let tabs = workspace
        .tabs
        .iter()
        .map(|tab| RecoveryTab {
            path: tab.path.clone(),
            source_text: tab.source_text.clone(),
            saved_snapshot: tab.saved_snapshot.clone(),
        })
        .collect();

    Some(RecoveryState {
        tabs,
        active_index: workspace.active_index,
    })
}

pub fn restore_workspace(state: &RecoveryState) -> TabWorkspace {
    if state.tabs.is_empty() {
        return TabWorkspace::new();
    }

    let tabs: Vec<Tab> = state
        .tabs
        .iter()
        .enumerate()
        .map(|(i, rt)| Tab {
            id: (i as u64) + 1,
            path: rt.path.clone(),
            document: parse_markdown(&rt.source_text),
            source_text: rt.source_text.clone(),
            saved_snapshot: rt.saved_snapshot.clone(),
            mode: EditorMode::Wysiwyg,
            active_block: 0,
            history: History::new(RECOVERY_HISTORY_DEPTH),
        })
        .collect();

    let active_index = state.active_index.min(tabs.len().saturating_sub(1));
    let next_id = (tabs.len() as u64) + 1;
    TabWorkspace {
        tabs,
        active_index,
        next_id,
    }
}

pub fn serialize_recovery(state: &RecoveryState) -> Result<String, serde_json::Error> {
    serde_json::to_string(state)
}

pub fn deserialize_recovery(json: &str) -> Result<RecoveryState, serde_json::Error> {
    serde_json::from_str(json)
}
