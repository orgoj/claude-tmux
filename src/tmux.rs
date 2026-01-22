use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;

use anyhow::{Context, Result};

use crate::detection::detect_tool;
use crate::session::{Pane, Session, Window};

/// Options for fetching the tmux session tree
#[derive(Debug, Clone)]
pub struct FetchOptions {
    /// Whether to detect AI tools in panes
    pub include_tool_detection: bool,
    /// Number of lines to capture for tool detection (ignored if include_tool_detection is false)
    pub tool_detection_lines: usize,
}

impl Default for FetchOptions {
    fn default() -> Self {
        Self {
            include_tool_detection: true,
            tool_detection_lines: 15,
        }
    }
}

/// Wrapper for tmux command execution
pub struct Tmux;

impl Tmux {
    /// Fetch the complete tmux session tree with configurable options
    ///
    /// This is the single source of truth for fetching session data.
    /// All other methods should use this internally.
    pub fn fetch_tree(options: FetchOptions) -> Result<Vec<Session>> {
        let output = Command::new("tmux")
            .args([
                "list-panes",
                "-a",
                "-F",
                "#{session_name}\t#{session_attached}\t#{pane_id}\t#{pane_index}\t#{pane_current_path}\t#{window_index}\t#{window_name}",
            ])
            .output()
            .context("Failed to execute tmux list-panes -a")?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if stderr.contains("no server running") || stderr.contains("no sessions") {
                return Ok(Vec::new());
            }
            anyhow::bail!("tmux list-panes -a failed: {}", stderr);
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        // Nested structure: session -> (attached, windows_map)
        // where windows_map: window_index -> (window_name, Vec<Pane>)
        type WindowsMap = HashMap<usize, (String, Vec<Pane>)>;
        let mut sessions_map: HashMap<String, (bool, WindowsMap)> = HashMap::new();

        for line in stdout.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() >= 7 {
                let session_name = parts[0].to_string();
                let attached = parts[1] == "1";
                let pane_id = parts[2].to_string();
                let pane_index: usize = parts[3].parse().unwrap_or(0);
                let current_path = PathBuf::from(parts[4]);
                let window_index: usize = parts[5].parse().unwrap_or(0);
                let window_name = parts[6].to_string();

                // Conditionally detect AI tool from pane content
                let detected_tool = if options.include_tool_detection {
                    Self::capture_pane(&pane_id, options.tool_detection_lines, true)
                        .ok()
                        .and_then(|content| detect_tool(&content))
                } else {
                    None
                };

                let pane = Pane {
                    id: pane_id,
                    pane_index,
                    window_index,
                    window_name: window_name.clone(),
                    current_path,
                    detected_tool,
                    git_context: None,
                    content: None,
                };

                // Get or create session entry
                let session_entry = sessions_map
                    .entry(session_name)
                    .or_insert_with(|| (attached, HashMap::new()));

                // Get or create window entry within session
                let window_entry = session_entry.1
                    .entry(window_index)
                    .or_insert_with(|| (window_name, Vec::new()));

                // Add pane to window
                window_entry.1.push(pane);
            }
        }

        // Convert nested HashMap to Vec<Session> with Vec<Window>
        let mut sessions: Vec<Session> = sessions_map
            .into_iter()
            .map(|(name, (attached, windows_map))| {
                // Convert HashMap<window_index, (window_name, Vec<Pane>)> to Vec<Window>
                let mut windows: Vec<Window> = windows_map
                    .into_iter()
                    .map(|(index, (window_name, mut panes))| {
                        // Sort panes within window by pane_index
                        panes.sort_by_key(|p| p.pane_index);
                        Window {
                            index,
                            name: window_name,
                            panes,
                        }
                    })
                    .collect();

                // Sort windows by index
                windows.sort_by_key(|w| w.index);

                Session {
                    name,
                    attached,
                    windows,
                }
            })
            .collect();

        sessions.sort_by(|a, b| {
            b.attached
                .cmp(&a.attached)
                .then_with(|| a.name.cmp(&b.name))
        });

        Ok(sessions)
    }

    /// List all tmux sessions with their panes (with default options)
    ///
    /// This is a convenience wrapper around fetch_tree() with default options.
    pub fn list_sessions() -> Result<Vec<Session>> {
        Self::fetch_tree(FetchOptions::default())
    }

    /// Capture the last N lines of a pane's content
    pub fn capture_pane(pane_id: &str, lines: usize, strip_empty: bool) -> Result<String> {
        // Plain text capture (no -e flag = no ANSI escape sequences)
        // This prevents overflow when displaying content from large panes in small preview boxes
        let output = Command::new("tmux")
            .args([
                "capture-pane",
                "-t",
                pane_id,
                "-p",  // print to stdout
                "-J",  // join wrapped lines
            ])
            .output()
            .context("Failed to capture pane")?;

        if !output.status.success() {
            anyhow::bail!("Failed to capture pane {}", pane_id);
        }

        let content = String::from_utf8_lossy(&output.stdout);

        if strip_empty {
            let non_empty: Vec<&str> = content.lines().filter(|l| !l.trim().is_empty()).collect();
            let start = non_empty.len().saturating_sub(lines);
            let last_lines = &non_empty[start..];
            Ok(last_lines.join("\n"))
        } else {
            let all_lines: Vec<&str> = content.lines().collect();
            let last_non_empty = all_lines
                .iter()
                .rposition(|l| !l.trim().is_empty())
                .map(|i| i + 1)
                .unwrap_or(0);
            let trimmed = &all_lines[..last_non_empty];
            let start = trimmed.len().saturating_sub(lines);
            let last_lines = &trimmed[start..];
            Ok(last_lines.join("\n"))
        }
    }

    /// Switch the current client to a specific pane
    pub fn switch_to_pane(target: &str) -> Result<()> {
        let status = Command::new("tmux")
            .args(["switch-client", "-t", target])
            .status()
            .context("Failed to switch to pane")?;

        if !status.success() {
            anyhow::bail!("Failed to switch to pane {}", target);
        }

        Ok(())
    }

    /// Create a new tmux session
    pub fn new_session(name: &str, path: &std::path::Path, start_claude: bool) -> Result<()> {
        let path_str = path.to_string_lossy();

        let status = Command::new("tmux")
            .args(["new-session", "-d", "-s", name, "-c", &path_str])
            .status()
            .context("Failed to create new session")?;

        if !status.success() {
            anyhow::bail!("Failed to create session {}", name);
        }

        if start_claude {
            let _ = Command::new("tmux")
                .args(["send-keys", "-t", name, "claude", "Enter"])
                .status();
        }

        Ok(())
    }

    /// Kill a tmux session
    pub fn kill_session(session: &str) -> Result<()> {
        let status = Command::new("tmux")
            .args(["kill-session", "-t", session])
            .status()
            .context("Failed to kill session")?;

        if !status.success() {
            anyhow::bail!("Failed to kill session {}", session);
        }

        Ok(())
    }

    /// Rename a tmux session
    pub fn rename_session(old_name: &str, new_name: &str) -> Result<()> {
        let status = Command::new("tmux")
            .args(["rename-session", "-t", old_name, new_name])
            .status()
            .context("Failed to rename session")?;

        if !status.success() {
            anyhow::bail!("Failed to rename session {} to {}", old_name, new_name);
        }

        Ok(())
    }

    /// Get the current pane target
    pub fn current_pane() -> Result<Option<String>> {
        let output = Command::new("tmux")
            .args([
                "display-message",
                "-p",
                "#{session_name}:#{window_index}.#{pane_index}",
            ])
            .output()
            .context("Failed to get current pane")?;

        if !output.status.success() {
            return Ok(None);
        }

        let target = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if target.is_empty() {
            Ok(None)
        } else {
            Ok(Some(target))
        }
    }

    /// Capture all panes in a session for multi-pane preview
    pub fn capture_session_panes(session_name: &str) -> Result<Vec<Pane>> {
        // List all windows in the session (not just panes in active window!)
        // list-panes -t session returns only active window panes
        // list-windows -t session returns all windows with their main pane IDs
        let output = Command::new("tmux")
            .args([
                "list-windows",
                "-t",
                session_name,
                "-F",
                "#{window_index}\t#{window_name}\t#{pane_id}\t#{pane_current_path}",
            ])
            .output()
            .context("Failed to list windows in session")?;

        if !output.status.success() {
            anyhow::bail!("Failed to list windows for session {}", session_name);
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut panes = Vec::new();

        for line in stdout.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() >= 4 {
                let window_index = parts[0].parse().unwrap_or(0);
                let window_name = parts[1].to_string();
                let pane_id = parts[2].to_string();
                let current_path = PathBuf::from(parts[3]);

                // Capture content for this window's main pane
                let content = Self::capture_pane(&pane_id, usize::MAX, false)?;

                panes.push(Pane {
                    id: pane_id,
                    pane_index: 0, // Main pane of each window
                    window_index,
                    window_name,
                    current_path,
                    detected_tool: None, // Not needed for session preview
                    git_context: None,   // Not needed for session preview
                    content: Some(content),
                });
            }
        }

        Ok(panes)
    }

    /// Prepare pane content for display (trim trailing blanks, take last N lines)
    pub fn prepare_pane_content(raw: &str, max_lines: usize) -> Vec<String> {
        let lines: Vec<String> = raw.lines().map(String::from).collect();

        // Trim trailing blank lines
        let mut trimmed = lines;
        while trimmed.last().is_some_and(|l| l.trim().is_empty()) {
            trimmed.pop();
        }

        // Take last N lines
        let start = trimmed.len().saturating_sub(max_lines);
        trimmed[start..].to_vec()
    }
}
