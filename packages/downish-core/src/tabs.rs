use std::path::PathBuf;

use crate::history::History;
use crate::markdown::{Document, parse_markdown, serialize_markdown};

const DEFAULT_HISTORY_DEPTH: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorMode {
    Wysiwyg,
    Source,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    pub id: u64,
    pub path: Option<PathBuf>,
    pub document: Document,
    pub source_text: String,
    pub saved_snapshot: String,
    pub mode: EditorMode,
    pub active_block: usize,
    pub history: History<Document>,
}

impl Tab {
    fn empty(id: u64) -> Self {
        Self {
            id,
            path: None,
            document: Document::empty(),
            source_text: String::new(),
            saved_snapshot: String::new(),
            mode: EditorMode::Wysiwyg,
            active_block: 0,
            history: History::new(DEFAULT_HISTORY_DEPTH),
        }
    }

    fn from_file(id: u64, path: PathBuf, markdown: &str) -> Self {
        let document = parse_markdown(markdown);
        let source_text = serialize_markdown(&document);
        Self {
            id,
            path: Some(path),
            document,
            source_text: source_text.clone(),
            saved_snapshot: source_text,
            mode: EditorMode::Wysiwyg,
            active_block: 0,
            history: History::new(DEFAULT_HISTORY_DEPTH),
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.source_text != self.saved_snapshot
    }

    pub fn is_pristine_empty(&self) -> bool {
        self.path.is_none() && self.source_text.is_empty() && !self.is_dirty()
    }

    pub fn display_title(&self, untitled_label: &str) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .map(ToString::to_string)
            .unwrap_or_else(|| untitled_label.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabWorkspace {
    pub tabs: Vec<Tab>,
    pub active_index: usize,
    pub next_id: u64,
}

impl TabWorkspace {
    pub fn new() -> Self {
        Self {
            tabs: vec![Tab::empty(1)],
            active_index: 0,
            next_id: 2,
        }
    }

    pub fn active_tab(&self) -> &Tab {
        &self.tabs[self.active_index]
    }

    pub fn first_dirty_tab(&self) -> Option<usize> {
        self.tabs.iter().position(Tab::is_dirty)
    }

    pub fn new_tab(&self) -> Self {
        let mut tabs = self.tabs.clone();
        tabs.push(Tab::empty(self.next_id));
        Self {
            active_index: tabs.len() - 1,
            tabs,
            next_id: self.next_id + 1,
        }
    }

    pub fn open_document(&self, path: PathBuf, markdown: &str) -> Self {
        if let Some(existing_idx) = self
            .tabs
            .iter()
            .position(|t| t.path.as_ref() == Some(&path))
        {
            return self.select_tab(existing_idx);
        }

        let new_tab = Tab::from_file(self.next_id, path, markdown);
        if self.tabs.len() == 1 && self.tabs[0].is_pristine_empty() {
            return Self {
                tabs: vec![new_tab],
                active_index: 0,
                next_id: self.next_id + 1,
            };
        }

        let mut tabs = self.tabs.clone();
        tabs.push(new_tab);
        Self {
            active_index: tabs.len() - 1,
            tabs,
            next_id: self.next_id + 1,
        }
    }

    pub fn open_new_file(&self, path: PathBuf) -> Self {
        self.open_document(path, "")
    }

    pub fn close_tab(&self, index: usize) -> Self {
        if index >= self.tabs.len() {
            return self.clone();
        }
        if self.tabs.len() == 1 {
            return Self {
                tabs: vec![Tab::empty(self.next_id)],
                active_index: 0,
                next_id: self.next_id + 1,
            };
        }

        let mut tabs = self.tabs.clone();
        tabs.remove(index);
        let active_index = if self.active_index >= tabs.len() {
            tabs.len() - 1
        } else if index < self.active_index {
            self.active_index - 1
        } else {
            self.active_index
        };

        Self {
            tabs,
            active_index,
            next_id: self.next_id,
        }
    }

    pub fn select_tab(&self, index: usize) -> Self {
        if index >= self.tabs.len() {
            return self.clone();
        }
        Self {
            tabs: self.tabs.clone(),
            active_index: index,
            next_id: self.next_id,
        }
    }

    pub fn next_tab(&self) -> Self {
        let next = (self.active_index + 1) % self.tabs.len();
        self.select_tab(next)
    }

    pub fn prev_tab(&self) -> Self {
        let prev = if self.active_index == 0 {
            self.tabs.len() - 1
        } else {
            self.active_index - 1
        };
        self.select_tab(prev)
    }

    fn map_active(&self, transform: impl FnOnce(&Tab) -> Tab) -> Self {
        let mut transform = Some(transform);
        let tabs = self
            .tabs
            .iter()
            .enumerate()
            .map(|(i, tab)| {
                if i == self.active_index {
                    transform.take().map_or_else(|| tab.clone(), |f| f(tab))
                } else {
                    tab.clone()
                }
            })
            .collect();
        Self {
            tabs,
            active_index: self.active_index,
            next_id: self.next_id,
        }
    }

    pub fn update_active_document(&self, document: Document, record_history: bool) -> Self {
        self.map_active(|tab| {
            let history = if record_history && tab.document != document {
                tab.history.push(tab.document.clone())
            } else {
                tab.history.clone()
            };
            let source_text = serialize_markdown(&document);
            let active_block = tab.active_block.min(document.blocks.len().saturating_sub(1));
            Tab {
                document,
                source_text,
                active_block,
                history,
                ..tab.clone()
            }
        })
    }

    pub fn set_active_block(&self, block_index: usize) -> Self {
        self.map_active(|tab| Tab {
            active_block: block_index.min(tab.document.blocks.len().saturating_sub(1)),
            ..tab.clone()
        })
    }

    pub fn update_active_source(&self, source: String) -> Self {
        self.map_active(|tab| Tab {
            source_text: source,
            ..tab.clone()
        })
    }

    pub fn toggle_active_mode(&self) -> Self {
        self.map_active(|tab| match tab.mode {
            EditorMode::Wysiwyg => Tab {
                mode: EditorMode::Source,
                source_text: serialize_markdown(&tab.document),
                ..tab.clone()
            },
            EditorMode::Source => {
                let document = parse_markdown(&tab.source_text);
                let active_block = tab.active_block.min(document.blocks.len().saturating_sub(1));
                Tab {
                    mode: EditorMode::Wysiwyg,
                    document,
                    active_block,
                    ..tab.clone()
                }
            }
        })
    }

    pub fn mark_active_saved(&self, path: Option<PathBuf>) -> Self {
        self.map_active(|tab| {
            let synced_source = match tab.mode {
                EditorMode::Wysiwyg => serialize_markdown(&tab.document),
                EditorMode::Source => tab.source_text.clone(),
            };
            Tab {
                path: path.or_else(|| tab.path.clone()),
                source_text: synced_source.clone(),
                saved_snapshot: synced_source,
                ..tab.clone()
            }
        })
    }

    pub fn undo_active(&self) -> Self {
        self.map_active(|tab| {
            let Some((next_history, prev_doc)) = tab.history.undo(tab.document.clone()) else {
                return tab.clone();
            };
            let source_text = serialize_markdown(&prev_doc);
            let active_block = tab.active_block.min(prev_doc.blocks.len().saturating_sub(1));
            Tab {
                document: prev_doc,
                source_text,
                active_block,
                history: next_history,
                ..tab.clone()
            }
        })
    }

    pub fn redo_active(&self) -> Self {
        self.map_active(|tab| {
            let Some((next_history, next_doc)) = tab.history.redo(tab.document.clone()) else {
                return tab.clone();
            };
            let source_text = serialize_markdown(&next_doc);
            let active_block = tab.active_block.min(next_doc.blocks.len().saturating_sub(1));
            Tab {
                document: next_doc,
                source_text,
                active_block,
                history: next_history,
                ..tab.clone()
            }
        })
    }
}

impl Default for TabWorkspace {
    fn default() -> Self {
        Self::new()
    }
}
