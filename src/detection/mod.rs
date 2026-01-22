mod claude;

pub use claude::ClaudeDetector;

/// Type of AI tool detected in a pane
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolType {
    Claude,
    // Future: Gemini, Aider, Cursor, ...
}

impl ToolType {
    pub fn name(&self) -> &'static str {
        match self {
            ToolType::Claude => "Claude",
        }
    }

    pub fn symbol(&self) -> &'static str {
        match self {
            ToolType::Claude => "●",
        }
    }
}

/// Status of an AI tool
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToolStatus {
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

impl ToolStatus {
    pub fn label(&self) -> &'static str {
        match self {
            ToolStatus::Idle => "idle",
            ToolStatus::Working => "working",
            ToolStatus::WaitingInput => "input",
            ToolStatus::Unknown => "unknown",
        }
    }
}

/// A detected AI tool with its status
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DetectedTool {
    pub tool_type: ToolType,
    pub status: ToolStatus,
}

/// Trait for AI tool detectors
pub trait ToolDetector: Send + Sync {
    /// Name of the tool this detector handles
    fn name(&self) -> &'static str;

    /// Detect if this tool is present in the pane content
    /// Returns None if not detected, Some(DetectedTool) if detected
    fn detect(&self, pane_content: &str) -> Option<DetectedTool>;
}

/// Get all registered tool detectors
pub fn get_detectors() -> Vec<Box<dyn ToolDetector>> {
    vec![Box::new(ClaudeDetector)]
}

/// Detect any AI tool in pane content using all registered detectors
pub fn detect_tool(pane_content: &str) -> Option<DetectedTool> {
    for detector in get_detectors() {
        if let Some(tool) = detector.detect(pane_content) {
            return Some(tool);
        }
    }
    None
}
