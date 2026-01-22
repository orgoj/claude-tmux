use std::path::PathBuf;

use crate::detection::DetectedTool;
use crate::git::GitContext;

/// Status of a Claude Code instance in a pane
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClaudeCodeStatus {
    /// Waiting at prompt, ready for input
    Idle,
    /// Actively processing a request
    Working,
    /// Awaiting user confirmation/input (y/n prompt, etc.)
    WaitingInput,
    /// Cannot determine status
    #[default]
    Unknown,
}

impl ClaudeCodeStatus {
    /// Returns the display symbol for this status
    pub fn symbol(&self) -> &'static str {
        match self {
            ClaudeCodeStatus::Idle => "○",
            ClaudeCodeStatus::Working => "●",
            ClaudeCodeStatus::WaitingInput => "◐",
            ClaudeCodeStatus::Unknown => "?",
        }
    }

    /// Returns the display label for this status
    pub fn label(&self) -> &'static str {
        match self {
            ClaudeCodeStatus::Idle => "idle",
            ClaudeCodeStatus::Working => "working",
            ClaudeCodeStatus::WaitingInput => "input",
            ClaudeCodeStatus::Unknown => "unknown",
        }
    }
}

/// Convert from new ToolStatus to ClaudeCodeStatus
impl From<crate::detection::ToolStatus> for ClaudeCodeStatus {
    fn from(status: crate::detection::ToolStatus) -> Self {
        match status {
            crate::detection::ToolStatus::Idle => ClaudeCodeStatus::Idle,
            crate::detection::ToolStatus::Working => ClaudeCodeStatus::Working,
            crate::detection::ToolStatus::WaitingInput => ClaudeCodeStatus::WaitingInput,
            crate::detection::ToolStatus::Unknown => ClaudeCodeStatus::Unknown,
        }
    }
}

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

    /// Returns the tmux target for this pane (session:window.pane format)
    pub fn tmux_target(&self, session_name: &str) -> String {
        format!("{}:{}.{}", session_name, self.window_index, self.pane_index)
    }

    /// Returns true if this pane has an AI tool running
    pub fn has_ai_tool(&self) -> bool {
        self.detected_tool.is_some()
    }
}

/// A tmux session containing panes
#[derive(Debug, Clone)]
pub struct Session {
    /// Session name
    pub name: String,
    /// Whether a client is attached to this session
    pub attached: bool,
    /// All panes in this session (across all windows)
    pub panes: Vec<Pane>,
}

impl Session {
    /// Returns true if any pane in this session has an AI tool running
    pub fn has_ai_tool(&self) -> bool {
        self.panes.iter().any(|p| p.has_ai_tool())
    }

    /// Count of panes with AI tools
    pub fn ai_tool_count(&self) -> usize {
        self.panes.iter().filter(|p| p.has_ai_tool()).count()
    }
}

/// A Claude Code instance running in a tmux pane (legacy, but still used by app)
#[derive(Debug, Clone)]
pub struct ClaudeInstance {
    // Session info
    /// Session name
    pub session_name: String,
    /// Whether a client is attached to this session
    pub session_attached: bool,

    // Window info
    /// Window index within the session
    pub window_index: usize,
    /// Window name
    pub window_name: String,

    // Pane info
    /// Pane ID (e.g., "%0")
    pub pane_id: String,
    /// Pane index within the window
    pub pane_index: usize,

    // Claude info
    /// Working directory of the pane
    pub working_directory: PathBuf,
    /// Status of Claude Code
    pub status: ClaudeCodeStatus,
    /// Git context, if the working directory is a git repository
    pub git_context: Option<GitContext>,
}

impl ClaudeInstance {
    /// Returns a display name combining session, window, and pane info
    pub fn display_name(&self) -> String {
        format!(
            "{}:{}.{}",
            self.session_name, self.window_index, self.pane_index
        )
    }

    /// Returns a shortened version of the working directory for display
    pub fn display_path(&self) -> String {
        let path = &self.working_directory;

        // Try to replace home directory with ~
        if let Some(home) = dirs::home_dir() {
            if let Ok(stripped) = path.strip_prefix(&home) {
                return format!("~/{}", stripped.display());
            }
        }

        path.display().to_string()
    }

    /// Returns the tmux target for this pane (for switch-client, send-keys, etc.)
    pub fn tmux_target(&self) -> String {
        format!(
            "{}:{}.{}",
            self.session_name, self.window_index, self.pane_index
        )
    }
}
