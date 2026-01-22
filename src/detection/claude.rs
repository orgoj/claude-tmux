use super::{DetectedTool, ToolDetector, ToolStatus, ToolType};

/// Detector for Claude Code CLI
pub struct ClaudeDetector;

impl ToolDetector for ClaudeDetector {
    fn name(&self) -> &'static str {
        "Claude"
    }

    fn detect(&self, pane_content: &str) -> Option<DetectedTool> {
        // First check if this looks like Claude at all
        if !is_claude_pane(pane_content) {
            return None;
        }

        // Determine status
        let status = detect_status(pane_content);

        Some(DetectedTool {
            tool_type: ToolType::Claude,
            status,
        })
    }
}

/// Check if pane content looks like Claude Code
fn is_claude_pane(content: &str) -> bool {
    // Claude has a distinctive input field with ❯ prompt and border
    if has_input_field(content) {
        return true;
    }

    // Also check for Claude-specific UI elements
    if content.contains("Claude") && content.contains("Anthropic") {
        return true;
    }

    // Check for permission prompts
    if content.contains("Do you want to proceed?") {
        return true;
    }

    // Check for AskUserQuestion menu
    if content.contains("Enter to select") && content.contains("to navigate") {
        return true;
    }

    false
}

/// Detect Claude Code status from pane content
fn detect_status(content: &str) -> ToolStatus {
    // Step 1: Detect input field by its visual structure
    if has_input_field(content) {
        // Step 2: Check if interruptable (working)
        if content.contains("ctrl+c") && content.contains("to interrupt") {
            return ToolStatus::Working;
        }
        return ToolStatus::Idle;
    }

    // No input field - check for permission prompt (legacy format)
    if content.contains("[y/n]") || content.contains("[Y/n]") {
        return ToolStatus::WaitingInput;
    }

    // Detect permission prompt (new format)
    if content.contains("Do you want to proceed?") {
        return ToolStatus::WaitingInput;
    }

    // Detect AskUserQuestion menu interface
    if content.contains("Enter to select") && content.contains("to navigate") {
        return ToolStatus::WaitingInput;
    }

    ToolStatus::Unknown
}

/// Detect input field: prompt line (❯) with border directly above it
fn has_input_field(content: &str) -> bool {
    let lines: Vec<&str> = content.lines().collect();

    for (i, line) in lines.iter().enumerate() {
        if line.contains('❯') {
            // Check if line above is a border
            if i > 0 && lines[i - 1].contains('─') {
                return true;
            }
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_working() {
        let content = "* (ctrl+c to interrupt)\n─────\n❯ hello";
        let result = ClaudeDetector.detect(content);
        assert!(result.is_some());
        let tool = result.unwrap();
        assert_eq!(tool.tool_type, ToolType::Claude);
        assert_eq!(tool.status, ToolStatus::Working);
    }

    #[test]
    fn test_detect_idle() {
        let content = "● Done\n─────\n❯ hello";
        let result = ClaudeDetector.detect(content);
        assert!(result.is_some());
        let tool = result.unwrap();
        assert_eq!(tool.tool_type, ToolType::Claude);
        assert_eq!(tool.status, ToolStatus::Idle);
    }

    #[test]
    fn test_detect_waiting_input() {
        let content = "Delete files? [y/n]";
        let result = ClaudeDetector.detect(content);
        assert!(result.is_some());
        let tool = result.unwrap();
        assert_eq!(tool.status, ToolStatus::WaitingInput);
    }

    #[test]
    fn test_not_claude() {
        let content = "$ ls -la\nsome files";
        let result = ClaudeDetector.detect(content);
        assert!(result.is_none());
    }
}
