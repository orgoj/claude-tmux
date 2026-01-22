use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;

use anyhow::{Context, Result};

use crate::detection::detect_tool;
use crate::git::GitContext;
use crate::session::{ClaudeCodeStatus, ClaudeInstance, Pane, Session};

/// Wrapper for tmux command execution
pub struct Tmux;

impl Tmux {
    /// List all Claude Code instances across all tmux sessions
    /// Uses content-based detection instead of process detection
    pub fn list_claude_instances() -> Result<Vec<ClaudeInstance>> {
        // Get all panes in a single tmux call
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
        let mut instances: Vec<ClaudeInstance> = Vec::new();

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

                // Detect AI tool from pane content
                if let Some(detected) = Self::capture_pane(&pane_id, 15, true)
                    .ok()
                    .and_then(|content| detect_tool(&content))
                {
                    // Only add if we detected an AI tool
                    let status: ClaudeCodeStatus = detected.status.into();
                    let git_context = GitContext::detect(&current_path);

                    instances.push(ClaudeInstance {
                        session_name,
                        session_attached: attached,
                        window_index,
                        window_name,
                        pane_id,
                        pane_index,
                        working_directory: current_path,
                        status,
                        git_context,
                    });
                }
            }
        }

        // Sort by: attached sessions first, then session name, then window index, then pane index
        instances.sort_by(|a, b| {
            b.session_attached
                .cmp(&a.session_attached)
                .then_with(|| a.session_name.cmp(&b.session_name))
                .then_with(|| a.window_index.cmp(&b.window_index))
                .then_with(|| a.pane_index.cmp(&b.pane_index))
        });

        Ok(instances)
    }

    /// List Claude instances without git context (for fast initial loading)
    pub fn list_claude_instances_basic() -> Result<Vec<ClaudeInstance>> {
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
        let mut instances: Vec<ClaudeInstance> = Vec::new();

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

                // Detect AI tool from pane content
                if let Some(detected) = Self::capture_pane(&pane_id, 15, true)
                    .ok()
                    .and_then(|content| detect_tool(&content))
                {
                    let status: ClaudeCodeStatus = detected.status.into();

                    instances.push(ClaudeInstance {
                        session_name,
                        session_attached: attached,
                        window_index,
                        window_name,
                        pane_id,
                        pane_index,
                        working_directory: current_path,
                        status,
                        git_context: None, // Loaded separately for performance
                    });
                }
            }
        }

        instances.sort_by(|a, b| {
            b.session_attached
                .cmp(&a.session_attached)
                .then_with(|| a.session_name.cmp(&b.session_name))
                .then_with(|| a.window_index.cmp(&b.window_index))
                .then_with(|| a.pane_index.cmp(&b.pane_index))
        });

        Ok(instances)
    }

    /// List all tmux sessions with their panes (for future tree view)
    pub fn list_sessions() -> Result<Vec<Session>> {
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
        let mut sessions_map: HashMap<String, (bool, Vec<Pane>)> = HashMap::new();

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

                // Detect AI tool from pane content
                let detected_tool = Self::capture_pane(&pane_id, 15, true)
                    .ok()
                    .and_then(|content| detect_tool(&content));

                let pane = Pane {
                    id: pane_id,
                    pane_index,
                    window_index,
                    window_name,
                    current_path,
                    detected_tool,
                    git_context: None,
                };

                sessions_map
                    .entry(session_name)
                    .or_insert_with(|| (attached, Vec::new()))
                    .1
                    .push(pane);
            }
        }

        let mut sessions: Vec<Session> = sessions_map
            .into_iter()
            .map(|(name, (attached, mut panes))| {
                panes.sort_by(|a, b| {
                    a.window_index
                        .cmp(&b.window_index)
                        .then_with(|| a.pane_index.cmp(&b.pane_index))
                });
                Session {
                    name,
                    attached,
                    panes,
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

    /// Capture the last N lines of a pane's content
    pub fn capture_pane(pane_id: &str, lines: usize, strip_empty: bool) -> Result<String> {
        let output = Command::new("tmux")
            .args([
                "capture-pane",
                "-t",
                pane_id,
                "-p",
                "-J",
                "-e",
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
}
