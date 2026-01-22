use std::path::PathBuf;

use crate::detection::DetectedTool;
use crate::git::GitContext;

/// A tmux pane within a session
#[derive(Debug, Clone)]
pub struct Pane {
    /// Pane ID (e.g., "%0")
    pub id: String,
    /// Pane index within the window
    pub pane_index: usize,
    /// Window index
    pub window_index: usize,
    /// Window name
    pub window_name: String,
    /// Current working directory
    pub current_path: PathBuf,
    /// Detected AI tool (Claude, Gemini, etc.) if any
    pub detected_tool: Option<DetectedTool>,
    /// Git context, if the working directory is a git repository
    pub git_context: Option<GitContext>,
    /// Optional pane content (captured text from tmux)
    pub content: Option<String>,
}

impl Pane {
    /// Returns a shortened version of the working directory for display
    pub fn display_path(&self) -> String {
        if let Some(home) = dirs::home_dir() {
            if let Ok(stripped) = self.current_path.strip_prefix(&home) {
                return format!("~/{}", stripped.display());
            }
        }
        self.current_path.display().to_string()
    }

    /// Returns true if this pane has an AI tool running
    pub fn has_ai_tool(&self) -> bool {
        self.detected_tool.is_some()
    }
}

/// A tmux window containing panes
#[derive(Debug, Clone)]
pub struct Window {
    /// Window index within the session
    pub index: usize,
    /// Window name
    #[allow(dead_code)] // Used in UI rendering via Pane.window_name
    pub name: String,
    /// All panes in this window
    pub panes: Vec<Pane>,
}

/// A tmux session containing windows
#[derive(Debug, Clone)]
pub struct Session {
    /// Session name
    pub name: String,
    /// Whether a client is attached to this session
    pub attached: bool,
    /// All windows in this session
    pub windows: Vec<Window>,
}

impl Session {
    /// Returns an iterator over all panes in all windows
    pub fn all_panes(&self) -> impl Iterator<Item = &Pane> {
        self.windows.iter().flat_map(|w| w.panes.iter())
    }

    /// Returns a mutable iterator over all panes in all windows
    pub fn all_panes_mut(&mut self) -> impl Iterator<Item = &mut Pane> {
        self.windows.iter_mut().flat_map(|w| w.panes.iter_mut())
    }

    /// Count total number of panes across all windows
    pub fn pane_count(&self) -> usize {
        self.windows.iter().map(|w| w.panes.len()).sum()
    }
}

/// Reference to a selected pane with its parent session info
/// Used to provide access to pane data along with session context
#[derive(Debug, Clone)]
pub struct SelectedPane<'a> {
    pub session: &'a Session,
    pub pane: &'a Pane,
}

impl<'a> SelectedPane<'a> {
    /// Returns the tmux target for this pane (session:window.pane format)
    pub fn tmux_target(&self) -> String {
        format!(
            "{}:{}.{}",
            self.session.name, self.pane.window_index, self.pane.pane_index
        )
    }
}
