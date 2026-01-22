//! UI rendering for the TUI application
//!
//! This module provides all rendering functionality:
//! - Main layout and components (header, session list, preview, status, footer)
//! - Modal dialogs for user input
//! - Help screen and message overlays

mod dialogs;
mod help;

use ansi_to_tui::IntoText;
use ratatui::{
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Clear, List, ListItem, Paragraph, StatefulWidget},
    Frame,
};
use crate::app::{App, LoadingState, Mode};
use crate::detection::ToolStatus;
use crate::session::SelectedPane;

/// Render the application UI
pub fn render(frame: &mut Frame, app: &mut App) {
    let area = frame.area();

    // Calculate preview height (roughly 50% of available space, min 8, max 20 lines)
    let available_height = area.height.saturating_sub(4); // minus header, status, footer
    let preview_height = (available_height * 50 / 100).clamp(8, 20);

    // Main layout: header, spacing, session list, preview, status bar, footer
    let layout = Layout::vertical([
        Constraint::Length(1),              // Header
        Constraint::Length(1),              // Spacing after header
        Constraint::Min(3),                 // Session list
        Constraint::Length(preview_height), // Preview pane
        Constraint::Length(1),              // Status bar
        Constraint::Length(1),              // Footer
    ])
    .split(area);

    render_header(frame, app, layout[0]);
    // layout[1] is empty spacing
    render_session_list(frame, app, layout[2]);
    render_preview(frame, app, layout[3]);
    render_status_bar(frame, app, layout[4]);
    render_footer(frame, app, layout[5]);

    // Render modal overlays
    match &app.mode {
        Mode::ConfirmAction => {
            dialogs::render_confirm_action(frame, app);
        }
        Mode::NewSession {
            name,
            path,
            field,
            path_suggestions,
            path_selected,
        } => {
            dialogs::render_new_session_dialog(
                frame,
                name,
                path,
                *field,
                path_suggestions,
                *path_selected,
            );
        }
        Mode::Rename { old_name, new_name } => {
            dialogs::render_rename_dialog(frame, old_name, new_name);
        }
        Mode::Commit { message } => {
            dialogs::render_commit_dialog(frame, message);
        }
        Mode::NewWorktree {
            branch_input,
            selected_branch,
            worktree_path,
            session_name,
            field,
            path_suggestions,
            path_selected,
            ..
        } => {
            dialogs::render_new_worktree_dialog(
                frame,
                app,
                branch_input,
                *selected_branch,
                worktree_path,
                session_name,
                *field,
                path_suggestions,
                *path_selected,
            );
        }
        Mode::Filter { input } => {
            render_filter_bar(frame, input, layout[3]);
        }
        Mode::CreatePullRequest {
            title,
            body,
            base_branch,
            field,
        } => {
            dialogs::render_create_pr_dialog(frame, title, body, base_branch, *field);
        }
        Mode::Help => {
            help::render_help(frame);
        }
        Mode::Normal | Mode::ActionMenu => {}
    }

    // Render error/message overlay
    if let Some(ref error) = app.error {
        help::render_message(frame, error, Color::Red);
    } else if let Some(ref message) = app.message {
        help::render_message(frame, message, Color::Green);
    }
}

fn render_header(frame: &mut Frame, app: &App, area: Rect) {
    let current = app
        .current_pane
        .as_ref()
        .map(|s| format!(" attached: {} ", s))
        .unwrap_or_default();

    let title = format!(
        "─ claude-tmux ─{:─>width$}",
        current,
        width = area.width as usize - 15
    );

    let header = Paragraph::new(title).style(
        Style::default()
            .fg(Color::Rgb(215, 119, 87))
            .add_modifier(Modifier::BOLD),
    );

    frame.render_widget(header, area);
}

fn render_session_list(frame: &mut Frame, app: &mut App, area: Rect) {
    // Clear the area first to prevent stale content when list shrinks
    frame.render_widget(Clear, area);

    // Compute scroll state values before borrowing for items
    let selected_index = app.compute_flat_list_index();
    let total_items = app.compute_total_list_items();
    let visible_height = area.height as usize;

    // Take scroll_state out of app to avoid borrow conflicts
    let mut scroll_state = std::mem::take(&mut app.scroll_state);

    let visible_panes = app.visible_panes();

    if visible_panes.is_empty() {
        let empty_msg = match app.loading_state {
            LoadingState::NotStarted | LoadingState::LoadingInstances => {
                "Loading sessions..."
            }
            LoadingState::LoadingGitContexts | LoadingState::Complete => {
                if app.filter.is_empty() && app.show_ai_only {
                    "No AI tool panes found. Press 'f' to show all panes, or 'n' to create a new session."
                } else if app.filter.is_empty() {
                    "No sessions found. Press 'n' to create a new session."
                } else {
                    "No panes match the filter."
                }
            }
        };
        let paragraph = Paragraph::new(empty_msg)
            .style(Style::default().fg(Color::DarkGray))
            .alignment(Alignment::Center);
        frame.render_widget(paragraph, area);
        app.scroll_state = scroll_state;
        return;
    }

    let mut items: Vec<ListItem> = Vec::new();
    let mut current_session: Option<&str> = None;

    // Pre-compute which panes are last in their session for tree rendering
    let mut is_last_in_session: Vec<bool> = vec![false; visible_panes.len()];
    for i in 0..visible_panes.len() {
        let is_last = if i + 1 >= visible_panes.len() {
            true // Last pane overall
        } else {
            // Check if next pane is in a different session
            visible_panes[i].session.name != visible_panes[i + 1].session.name
        };
        is_last_in_session[i] = is_last;
    }

    for (i, sp) in visible_panes.iter().enumerate() {
        // Render session header when we enter a new session
        if current_session != Some(&sp.session.name) {
            current_session = Some(&sp.session.name);

            // Check if session header is selected
            let session_selected = app.selected.as_ref()
                .is_some_and(|sel| matches!(sel, crate::app::Selection::Session(name) if name == &sp.session.name));

            // Session header row
            let attached_indicator = if sp.session.attached {
                "[attached]"
            } else {
                ""
            };

            let base_style = if session_selected {
                Style::default()
                    .bg(Color::DarkGray)
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
                    .fg(Color::Rgb(215, 119, 87)) // Claude Code orange
                    .add_modifier(Modifier::BOLD)
            };

            // Selection marker for session header
            let session_marker = if session_selected { "▸" } else { " " };

            let header_line = Line::from(vec![
                Span::raw(session_marker),
                Span::styled(format!(" {} ", sp.session.name), base_style),
                Span::styled(
                    attached_indicator,
                    if session_selected {
                        Style::default().bg(Color::DarkGray).fg(Color::White)
                    } else {
                        Style::default().fg(Color::DarkGray)
                    }
                ),
            ]);
            items.push(ListItem::new(header_line));
        }

        let is_selected = app.selected.as_ref()
            .is_some_and(|sel| matches!(sel, crate::app::Selection::Pane(id) if id == &sp.pane.id));
        let is_current = app
            .current_pane
            .as_ref()
            .is_some_and(|c| c == &sp.tmux_target());

        // Show ▾ when action menu is open, ▸ when selected but collapsed
        let is_expanded = is_selected && matches!(app.mode, Mode::ActionMenu);
        let marker = if is_selected {
            if is_expanded { "▾" } else { "▸" }
        } else {
            " "
        };

        // Determine status display based on detected tool
        let (status_symbol, status_label, status_color) = if let Some(tool) = &sp.pane.detected_tool {
            let status = tool.status;
            let color = if is_selected {
                Color::White
            } else {
                match status {
                    ToolStatus::WaitingInput => Color::Rgb(229, 192, 123), // Yellow/Gold
                    ToolStatus::Working => Color::Rgb(152, 195, 121),     // Green
                    ToolStatus::Idle => Color::Rgb(153, 153, 153),        // Medium gray
                    ToolStatus::Unknown => Color::Rgb(102, 102, 102),     // Dark gray
                }
            };
            (
                match status {
                    ToolStatus::Idle => "○",
                    ToolStatus::Working => "●",
                    ToolStatus::WaitingInput => "◐",
                    ToolStatus::Unknown => "?",
                },
                format!("{} ({})", tool.tool_type.name(), status.label()),
                color,
            )
        } else {
            // No AI tool - use different symbol to distinguish from AI panes
            let color = if is_selected { Color::White } else { Color::DarkGray };
            ("·", String::new(), color)
        };

        let line_color = if is_selected { Color::White } else { status_color };

        let name_style = if is_selected {
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD)
        } else if is_current {
            Style::default().fg(line_color).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(line_color)
        };

        // Build git info spans
        let git_spans = if let Some(ref git) = sp.pane.git_context {
            let (open, close) = if git.is_worktree { ("[", "]") } else { ("(", ")") };
            let git_color = if is_selected { Color::White } else { Color::Rgb(215, 119, 87) };

            let mut status_str = String::new();
            if git.has_staged { status_str.push('+'); }
            if git.has_unstaged { status_str.push('*'); }

            let status_spans = if !status_str.is_empty() {
                let color = if git.has_staged && !git.has_unstaged {
                    Color::Green
                } else {
                    Color::Yellow
                };
                vec![Span::styled(format!(" {}", status_str), Style::default().fg(color))]
            } else {
                vec![]
            };

            let mut spans = vec![
                Span::raw(" "),
                Span::styled(open, Style::default().fg(git_color)),
                Span::styled(&git.branch, Style::default().fg(git_color)),
                Span::styled(close, Style::default().fg(git_color)),
            ];
            spans.extend(status_spans);
            spans
        } else if app.loading_state == LoadingState::LoadingGitContexts {
            vec![Span::styled(" (...)", Style::default().fg(Color::DarkGray))]
        } else {
            vec![]
        };

        // Build pane row with tree structure indent
        // Layout: "   ▸ ● ├─ 0:0  ~/path                   Claude (idle)    (branch) *"
        let pane_index_str = format!("{}:{}", sp.pane.window_index, sp.pane.pane_index);
        let tree_char = if is_last_in_session[i] { "└─" } else { "├─" };

        // Format path with fixed width (28 chars, truncate if needed)
        let path_display = sp.pane.display_path();
        let path_formatted = if path_display.len() > 28 {
            format!("…{}", &path_display[path_display.len()-27..])
        } else {
            format!("{:<28}", path_display)
        };

        let mut line_spans = vec![
            Span::raw(format!("   {} ", marker)), // Selection marker
            Span::styled(status_symbol, Style::default().fg(status_color)), // Status first!
            Span::raw(" "),
            Span::styled(format!("{} ", tree_char), Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{:<5}", pane_index_str),
                name_style,
            ),
            Span::raw(" "),
            Span::styled(
                path_formatted,
                Style::default().fg(if is_selected { Color::White } else { Color::Gray }),
            ),
            Span::raw(" "),
            Span::styled(
                format!("{:<16}", status_label),
                Style::default().fg(status_color),
            ),
        ];
        line_spans.extend(git_spans);

        let line = Line::from(line_spans);

        let style = if is_selected {
            Style::default()
                .fg(Color::White)
                .bg(Color::Rgb(215, 119, 87))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        };

        items.push(ListItem::new(line).style(style));

        // Show expanded content when in action menu mode
        if is_expanded {
            render_expanded_pane_content(app, sp, &mut items);
        }
    }

    // Scope the list rendering so borrows are released before we restore scroll_state
    {
        let list = List::new(items);
        let list_state = scroll_state.update(selected_index, total_items, visible_height);
        StatefulWidget::render(list, area, frame.buffer_mut(), list_state);
    }

    app.scroll_state = scroll_state;
}

/// Render the expanded content for a pane in action menu mode
fn render_expanded_pane_content<'a>(
    app: &'a App,
    sp: &SelectedPane<'a>,
    items: &mut Vec<ListItem<'a>>,
) {
    let label_style = Style::default().fg(Color::DarkGray);
    let value_style = Style::default().fg(Color::White);

    // Pane metadata row
    let attached_str = if sp.session.attached { "yes" } else { "no" };

    let meta_line = Line::from(vec![
        Span::raw("     "),
        Span::styled("session: ", label_style),
        Span::styled(&sp.session.name, value_style),
        Span::raw("  "),
        Span::styled("window: ", label_style),
        Span::styled(&sp.pane.window_name, value_style),
        Span::raw("  "),
        Span::styled("pane: ", label_style),
        Span::styled(format!("{}", sp.pane.pane_index), value_style),
        Span::raw("  "),
        Span::styled("attached: ", label_style),
        Span::styled(attached_str, value_style),
    ]);
    items.push(ListItem::new(meta_line));

    // Git metadata row (if available)
    if let Some(ref git) = sp.pane.git_context {
        let mut git_spans = vec![
            Span::raw("     "),
            Span::styled("branch: ", label_style),
            Span::styled(&git.branch, Style::default().fg(Color::Rgb(215, 119, 87))),
        ];

        if git.ahead > 0 || git.behind > 0 {
            git_spans.push(Span::raw("  "));
            if git.ahead > 0 {
                git_spans.push(Span::styled(
                    format!("↑{}", git.ahead),
                    Style::default().fg(Color::Green),
                ));
            }
            if git.behind > 0 {
                if git.ahead > 0 {
                    git_spans.push(Span::raw(" "));
                }
                git_spans.push(Span::styled(
                    format!("↓{}", git.behind),
                    Style::default().fg(Color::Red),
                ));
            }
        }

        // Show staged/unstaged status
        if git.has_staged {
            git_spans.push(Span::raw("  "));
            git_spans.push(Span::styled("staged: ", label_style));
            git_spans.push(Span::styled("yes", Style::default().fg(Color::Green)));
        }

        if git.has_unstaged {
            git_spans.push(Span::raw("  "));
            git_spans.push(Span::styled("unstaged: ", label_style));
            git_spans.push(Span::styled("yes", Style::default().fg(Color::Yellow)));
        }

        if git.is_worktree {
            git_spans.push(Span::raw("  "));
            git_spans.push(Span::styled("worktree: ", label_style));
            git_spans.push(Span::styled("yes", Style::default().fg(Color::Magenta)));
        }

        items.push(ListItem::new(Line::from(git_spans)));

        // PR status row (if available)
        if let Some(ref pr_info) = app.pr_info {
            let mut pr_spans = vec![
                Span::raw("     "),
                Span::styled("PR #", label_style),
                Span::styled(
                    format!("{}", pr_info.number),
                    Style::default().fg(Color::Cyan),
                ),
                Span::raw(": "),
            ];

            // State with color
            let (state_text, state_color) = match pr_info.state.as_str() {
                "OPEN" => ("open", Color::Green),
                "CLOSED" => ("closed", Color::Red),
                "MERGED" => ("merged", Color::Magenta),
                _ => (pr_info.state.as_str(), Color::Gray),
            };
            pr_spans.push(Span::styled(state_text, Style::default().fg(state_color)));

            // Mergeable status (only show for open PRs)
            if pr_info.state == "OPEN" {
                pr_spans.push(Span::raw("  "));
                let (merge_text, merge_color) = match pr_info.mergeable.as_str() {
                    "MERGEABLE" => ("ready to merge", Color::Green),
                    "CONFLICTING" => ("has conflicts", Color::Red),
                    _ => ("merge status unknown", Color::Yellow),
                };
                pr_spans.push(Span::styled(merge_text, Style::default().fg(merge_color)));
            }

            items.push(ListItem::new(Line::from(pr_spans)));
        }
    }

    // Separator
    let sep_line = Line::from(Span::styled(
        "     ────────────────────────",
        Style::default().fg(Color::DarkGray),
    ));
    items.push(ListItem::new(sep_line));

    // Action items
    for (action_idx, action) in app.available_actions.iter().enumerate() {
        let is_action_selected = action_idx == app.selected_action;
        let action_marker = if is_action_selected { "▸" } else { " " };
        let action_style = if is_action_selected {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default().fg(Color::White)
        };

        let action_line = Line::from(vec![
            Span::raw("     "),
            Span::styled(
                format!("{} {}", action_marker, action.label()),
                action_style,
            ),
        ]);
        items.push(ListItem::new(action_line));
    }

    // White separator at end of submenu
    let end_sep = Line::from(Span::styled("", Style::default().fg(Color::White)));
    items.push(ListItem::new(end_sep));
}

fn render_session_preview(frame: &mut Frame, app: &App, session_name: &str, area: Rect) {
    use ratatui::layout::{Constraint, Direction, Layout};
    use ratatui::widgets::{Block, Borders, Paragraph};

    // Get cached panes data
    let panes = match app.session_preview_cache.get(session_name) {
        Some(data) => &data.panes,
        None => {
            // Not yet cached - show loading message
            let block = Block::default()
                .title("Loading...")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::DarkGray));
            frame.render_widget(block, area);
            return;
        }
    };

    if panes.is_empty() {
        let msg = Paragraph::new("  No panes in session")
            .style(Style::default().fg(Color::DarkGray));
        frame.render_widget(msg, area);
        return;
    }

    // Calculate how many panes can fit horizontally
    const MIN_WIDTH: u16 = 20;
    let available_width = area.width.saturating_sub(2);
    let pane_count = ((available_width / MIN_WIDTH) as usize).min(panes.len()).max(1);

    // Create horizontal layout
    let constraints = vec![Constraint::Ratio(1, pane_count as u32); pane_count];
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(constraints)
        .split(area);

    // Render each pane
    for (i, pane) in panes.iter().take(pane_count).enumerate() {
        render_pane_box(frame, pane, chunks[i], area.height);
    }

    // Show "... +N more" if truncated
    if panes.len() > pane_count {
        let remaining = panes.len() - pane_count;
        let msg = format!("... +{} more", remaining);
        let msg_len = msg.len() as u16;
        let x = area.right().saturating_sub(msg_len + 2);
        let y = area.bottom().saturating_sub(1);

        if x < area.right() && y < area.bottom() {
            frame.render_widget(
                Paragraph::new(msg).style(Style::default().fg(Color::DarkGray)),
                Rect { x, y, width: msg_len, height: 1 }
            );
        }
    }
}

fn render_pane_box(frame: &mut Frame, pane: &crate::session::Pane, area: Rect, _preview_height: u16) {
    use ratatui::widgets::{Block, Borders, Paragraph};

    // Label: "window:pane (name)"
    let label = format!("{}:{} ({})", pane.window_index, pane.pane_index, pane.window_name);

    // Create bordered box
    let block = Block::default()
        .title(label)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    // Clear inner area to prevent stale content
    frame.render_widget(Clear, inner);

    // Prepare content (trim + take last N lines)
    let max_lines = inner.height as usize;
    let content = pane.content.as_deref().unwrap_or("");
    let lines = crate::tmux::Tmux::prepare_pane_content(content, max_lines);

    // Render content bottom-aligned
    if !lines.is_empty() {
        let start_y = inner.bottom().saturating_sub(lines.len() as u16);

        for (i, line) in lines.iter().enumerate() {
            let y = start_y + i as u16;
            if y >= inner.y && y < inner.bottom() {
                // Truncate line if too wide (unicode-safe)
                let max_width = inner.width as usize;
                let display_line: String = line.chars().take(max_width).collect();

                let para = Paragraph::new(display_line);
                frame.render_widget(
                    para,
                    Rect { x: inner.x, y, width: inner.width, height: 1 }
                );
            }
        }
    }
}

fn render_preview(frame: &mut Frame, app: &App, area: Rect) {
    // Clear preview area to prevent stale content
    frame.render_widget(Clear, area);

    // Draw separator lines at top and bottom
    let separator = "─".repeat(area.width as usize);

    let top_sep_area = Rect {
        x: area.x,
        y: area.y,
        width: area.width,
        height: 1,
    };
    let top_sep = Paragraph::new(separator.clone()).style(Style::default().fg(Color::DarkGray));
    frame.render_widget(top_sep, top_sep_area);

    let bottom_sep_area = Rect {
        x: area.x,
        y: area.y + area.height.saturating_sub(1),
        width: area.width,
        height: 1,
    };
    let bottom_sep = Paragraph::new(separator).style(Style::default().fg(Color::White));
    frame.render_widget(bottom_sep, bottom_sep_area);

    // Content area (between separators)
    let content_area = Rect {
        x: area.x,
        y: area.y + 1,
        width: area.width,
        height: area.height.saturating_sub(2),
    };

    // CRITICAL: Fill entire content area with blank lines to clear stale content
    let blank_lines: Vec<Line> = (0..content_area.height)
        .map(|_| Line::from(" ".repeat(content_area.width as usize)))
        .collect();
    let blank_fill = Paragraph::new(blank_lines);
    frame.render_widget(blank_fill, content_area);

    // Dispatch based on selection type
    match &app.selected {
        Some(crate::app::Selection::Session(session_name)) => {
            render_session_preview(frame, app, session_name, content_area);
            return;
        }
        Some(crate::app::Selection::Pane(_)) | None => {
            // Fall through to single-pane preview
        }
    }

    let content = match &app.preview_content {
        Some(text) if !text.is_empty() => text,
        _ => {
            let msg = Paragraph::new("  No preview available")
                .style(Style::default().fg(Color::DarkGray));
            frame.render_widget(msg, content_area);
            return;
        }
    };

    // Use plain text (no ANSI parsing needed since we capture without -e flag)
    let all_lines: Vec<&str> = content.lines().collect();

    // Take only the last N lines that fit in the content area
    let available_lines = content_area.height as usize;
    let start = all_lines.len().saturating_sub(available_lines);
    let visible_lines: Vec<Line> = all_lines[start..]
        .iter()
        .map(|&line| {
            // Truncate each line to fit width (unicode-safe)
            let truncated: String = line.chars().take(content_area.width as usize).collect();
            Line::from(truncated)
        })
        .collect();

    let preview = Paragraph::new(visible_lines);
    frame.render_widget(preview, content_area);
}

fn render_status_bar(frame: &mut Frame, app: &App, area: Rect) {
    let (working, waiting, _idle) = app.status_counts();
    let (total_sessions, total_panes) = app.total_counts();
    let visible_panes = app.visible_panes().len();

    let mut parts = vec![format!("{} sessions, {} panes", total_sessions, total_panes)];

    if app.show_ai_only {
        parts.push(format!("{} AI panes", visible_panes));
    }

    if working > 0 {
        parts.push(format!("{} working", working));
    }
    if waiting > 0 {
        parts.push(format!("{} awaiting input", waiting));
    }

    // Add loading indicator
    match app.loading_state {
        LoadingState::NotStarted | LoadingState::LoadingInstances => {
            parts.push("loading...".to_string());
        }
        LoadingState::LoadingGitContexts => {
            parts.push("loading git info...".to_string());
        }
        LoadingState::Complete => {}
    }

    let status = parts.join(" │ ");

    let filter_info = if !app.filter.is_empty() {
        format!(" │ filter: \"{}\"", app.filter)
    } else {
        String::new()
    };

    let ai_only_indicator = if app.show_ai_only {
        " │ [AI only]"
    } else {
        " │ [all panes]"
    };

    let text = format!("  {}{}{}", status, filter_info, ai_only_indicator);

    let bar = Paragraph::new(text).style(Style::default().fg(Color::DarkGray));

    frame.render_widget(bar, area);
}

fn render_footer(frame: &mut Frame, app: &App, area: Rect) {
    let hints = match app.mode {
        Mode::Normal => {
            "  ? help  jk navigate  l actions  ⏎ switch  n new  K kill  R reload  f toggle-AI  / filter  q quit"
        }
        Mode::ActionMenu => "  jk navigate  ⏎/l select  h/esc back  q quit",
        Mode::Filter { .. } => "  ⏎ apply  esc cancel",
        Mode::ConfirmAction => "  y/⏎ confirm  n/esc cancel",
        Mode::NewSession { .. } => "  ⏎ create  tab switch  ↑↓ select  → accept  esc cancel",
        Mode::Rename { .. } => "  ⏎ confirm  esc cancel",
        Mode::Commit { .. } => "  ⏎ commit  esc cancel",
        Mode::NewWorktree { .. } => "  ⏎ create  tab switch  ↑↓ select  → accept  esc cancel",
        Mode::CreatePullRequest { .. } => "  ⏎ create PR  tab switch  esc cancel",
        Mode::Help => "  q close",
    };

    let footer = Paragraph::new(hints).style(Style::default().fg(Color::DarkGray));

    frame.render_widget(footer, area);
}

fn render_filter_bar(frame: &mut Frame, input: &str, area: Rect) {
    frame.render_widget(Clear, area);
    let text = format!("  / {}", input);
    let bar = Paragraph::new(text).style(Style::default().fg(Color::Yellow));
    frame.render_widget(bar, area);
}
