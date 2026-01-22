//! Application state and business logic
//!
//! This module contains the core application state machine:
//! - `App` struct: main application state
//! - Mode handling and transitions
//! - Session actions and execution
//! - Dialog flows (rename, new session, worktree, PR)

mod helpers;
mod mode;

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use anyhow::Result;

use crate::git::{self, GitContext, PullRequestInfo};
use crate::scroll_state::ScrollState;
use crate::session::{SelectedPane, Session};
use crate::tmux::Tmux;

// Re-export types that are part of the public API
pub use mode::{CreatePullRequestField, Mode, NewSessionField, NewWorktreeField, SessionAction};

/// Selection type for navigable items (sessions or panes)
#[derive(Debug, Clone, PartialEq)]
pub enum Selection {
    /// A session header is selected
    Session(String),
    /// A pane is selected
    Pane(String),
}

/// Tree item representing a navigable element in the session/pane tree
#[derive(Debug, Clone)]
pub enum TreeItem {
    /// Session header
    Session {
        name: String,
        #[allow(dead_code)]
        attached: bool,
    },
    /// Pane under a session
    Pane {
        id: String,
        #[allow(dead_code)]
        session_name: String,
        #[allow(dead_code)]
        window_index: usize,
        #[allow(dead_code)]
        pane_index: usize,
    },
}

/// Cached preview data for a session (all panes)
#[derive(Debug, Clone)]
pub struct SessionPreviewData {
    pub panes: Vec<crate::session::Pane>,
    #[allow(dead_code)]
    pub captured_at: std::time::Instant,
}

/// Cached content for a single pane preview
#[derive(Debug, Clone)]
pub struct PaneContentCache {
    pub content: String,
    #[allow(dead_code)] // Reserved for future cache invalidation logic
    pub captured_at: std::time::Instant,
}

// Use helpers internally
use helpers::{default_worktree_path, expand_path, sanitize_for_session_name};

/// Loading state for progressive data loading
#[derive(Debug, Clone, Default, PartialEq)]
pub enum LoadingState {
    /// Not started loading yet
    #[default]
    NotStarted,
    /// Loading basic instance data
    LoadingInstances,
    /// Loading git contexts for panes
    LoadingGitContexts,
    /// All loading complete
    Complete,
}

/// Messages sent from background loading thread
pub enum LoadingMessage {
    /// Sessions loaded (without git context)
    Sessions(Vec<Session>),
    /// Git context loaded for a specific pane (session_idx, pane_id)
    GitContext {
        session_idx: usize,
        pane_id: String,
        context: Option<GitContext>,
    },
    /// All loading complete
    Complete,
}

/// Main application state
pub struct App {
    /// All tmux sessions with their panes
    pub sessions: Vec<Session>,
    /// Currently selected item (session header or pane)
    pub selected: Option<Selection>,
    /// Current UI mode
    pub mode: Mode,
    /// Whether the app should quit
    pub should_quit: bool,
    /// Current pane target (session:window.pane format)
    pub current_pane: Option<String>,
    /// Filter text for filtering panes
    pub filter: String,
    /// Show only panes with AI tools (toggle with 'f')
    pub show_ai_only: bool,
    /// Error message to display (clears on next action)
    pub error: Option<String>,
    /// Success message to display (clears on next action)
    pub message: Option<String>,
    /// Cached preview content for the selected pane
    pub preview_content: Option<String>,
    /// Available actions for the selected pane (computed when entering action menu)
    pub available_actions: Vec<SessionAction>,
    /// Currently highlighted action in ActionMenu mode
    pub selected_action: usize,
    /// Action pending confirmation
    pub pending_action: Option<SessionAction>,
    /// PR info for the selected pane (computed when entering action menu)
    pub pr_info: Option<PullRequestInfo>,
    /// Scroll state for the session/pane list
    pub scroll_state: ScrollState,
    /// Current loading state for progressive data loading
    pub loading_state: LoadingState,
    /// Receiver for background loading messages
    pub loading_receiver: Option<Receiver<LoadingMessage>>,
    /// Cached session preview data (multi-pane previews)
    pub session_preview_cache: std::collections::HashMap<String, SessionPreviewData>,
    /// Cached pane content (single pane previews) - keyed by pane_id
    pub pane_content_cache: std::collections::HashMap<String, PaneContentCache>,
    /// Last time refresh() was called (for request deduplication)
    pub last_refresh_time: Option<std::time::Instant>,
}

impl App {
    // =========================================================================
    // Initialization and core lifecycle
    // =========================================================================

    /// Create a new App instance (synchronous, loads all data before returning)
    ///
    /// This is the original blocking initialization. For faster startup, use
    /// `new_fast()` followed by `start_background_loading()`.
    #[allow(dead_code)]
    pub fn new() -> Result<Self> {
        let sessions = Tmux::list_sessions()?;
        let current_pane = Tmux::current_pane()?;

        let mut app = Self {
            sessions,
            selected: None,
            mode: Mode::Normal,
            should_quit: false,
            current_pane,
            filter: String::new(),
            show_ai_only: true, // Start with AI-only filter on (original behavior)
            error: None,
            message: None,
            preview_content: None,
            available_actions: Vec::new(),
            selected_action: 0,
            pending_action: None,
            pr_info: None,
            scroll_state: ScrollState::new(),
            loading_state: LoadingState::Complete,
            loading_receiver: None,
            session_preview_cache: std::collections::HashMap::new(),
            pane_content_cache: std::collections::HashMap::new(),
            last_refresh_time: None,
        };

        // Select first visible item by default
        app.select_first_item();
        app.update_preview();
        Ok(app)
    }

    /// Create a new App instance with fast startup (UI appears immediately)
    ///
    /// Call `start_background_loading()` after this to begin loading data.
    /// Call `poll_loading()` in the event loop to receive updates.
    pub fn new_fast() -> Result<Self> {
        // Only get current_pane - this is a single fast tmux call
        let current_pane = Tmux::current_pane()?;

        Ok(Self {
            sessions: Vec::new(),
            selected: None,
            mode: Mode::Normal,
            should_quit: false,
            current_pane,
            filter: String::new(),
            show_ai_only: true, // Start with AI-only filter on (original behavior)
            error: None,
            message: None,
            preview_content: None,
            available_actions: Vec::new(),
            selected_action: 0,
            pending_action: None,
            pr_info: None,
            scroll_state: ScrollState::new(),
            loading_state: LoadingState::NotStarted,
            loading_receiver: None,
            session_preview_cache: std::collections::HashMap::new(),
            pane_content_cache: std::collections::HashMap::new(),
            last_refresh_time: None,
        })
    }

    /// Start background loading of sessions and git contexts
    pub fn start_background_loading(&mut self) {
        let (tx, rx) = mpsc::channel();
        self.loading_receiver = Some(rx);
        self.loading_state = LoadingState::LoadingInstances;

        thread::spawn(move || {
            // Phase 1: Load all sessions with panes (with tool detection but without git context)
            match Tmux::list_sessions() {
                Ok(sessions) => {
                    // Collect pane paths before sending sessions
                    // Store as (session_idx, pane_id, path)
                    let pane_data: Vec<(usize, String, PathBuf)> = sessions
                        .iter()
                        .enumerate()
                        .flat_map(|(s_idx, session)| {
                            session.all_panes().map(move |pane| {
                                (s_idx, pane.id.clone(), pane.current_path.clone())
                            })
                        })
                        .collect();

                    // Send sessions to main thread
                    if tx.send(LoadingMessage::Sessions(sessions)).is_err() {
                        return; // Receiver dropped
                    }

                    // Phase 2: Load git contexts progressively for each pane
                    for (session_idx, pane_id, path) in pane_data {
                        let context = GitContext::detect(&path);
                        if tx
                            .send(LoadingMessage::GitContext {
                                session_idx,
                                pane_id,
                                context,
                            })
                            .is_err()
                        {
                            return; // Receiver dropped
                        }
                    }
                }
                Err(_) => {
                    // Send empty list on error
                    let _ = tx.send(LoadingMessage::Sessions(Vec::new()));
                }
            }

            // Signal completion
            let _ = tx.send(LoadingMessage::Complete);
        });
    }

    /// Poll for background loading updates (call this in the event loop)
    pub fn poll_loading(&mut self) {
        // Take the receiver out to avoid borrow conflicts
        let Some(rx) = self.loading_receiver.take() else {
            return;
        };

        let mut should_update_preview = false;
        let mut completed = false;

        // Process all available messages without blocking
        while let Ok(msg) = rx.try_recv() {
            match msg {
                LoadingMessage::Sessions(sessions) => {
                    self.sessions = sessions;
                    self.loading_state = LoadingState::LoadingGitContexts;
                    // Select first item when sessions are loaded
                    if self.selected.is_none() {
                        self.select_first_item();
                    }
                    should_update_preview = true;
                }
                LoadingMessage::GitContext {
                    session_idx,
                    pane_id,
                    context,
                } => {
                    if let Some(session) = self.sessions.get_mut(session_idx) {
                        // Find the pane by ID across all windows
                        if let Some(pane) = session.all_panes_mut().find(|p| p.id == pane_id) {
                            pane.git_context = context;
                        }
                    }
                }
                LoadingMessage::Complete => {
                    self.loading_state = LoadingState::Complete;
                    completed = true;
                    break;
                }
            }
        }

        // Put the receiver back if not completed
        if !completed {
            self.loading_receiver = Some(rx);
        }

        // Update preview after receiver is handled
        if should_update_preview {
            self.update_preview();
        }
    }

    /// Check if loading is still in progress
    pub fn is_loading(&self) -> bool {
        self.loading_state != LoadingState::Complete
    }

    /// Update the preview content for the currently selected pane or session
    pub fn update_preview(&mut self) {
        const PREVIEW_LINES: usize = 15;

        match &self.selected {
            Some(Selection::Session(session_name)) => {
                // For session selection, populate the cache if needed
                let session_name = session_name.clone();
                self.get_or_capture_session_panes(&session_name);
                // Clear preview_content since session preview uses different rendering
                self.preview_content = None;
                return;
            }
            Some(Selection::Pane(_)) | None => {
                // Fall through to pane preview logic
            }
        }

        // Check if selected pane is the current pane (where we're running)
        let is_current = self.current_pane.as_ref().is_some_and(|current| {
            self.selected_pane()
                .map(|sp| sp.tmux_target() == *current)
                .unwrap_or(false)
        });

        if is_current {
            // Don't capture our own pane - would show recursive UI
            self.preview_content = Some("(This is the current pane where claude-tmux is running)".to_string());
            return;
        }

        let pane_id = self.selected_pane().map(|sp| sp.pane.id.clone());

        self.preview_content = pane_id.and_then(|id| {
            // Check cache first
            if let Some(cached) = self.pane_content_cache.get(&id) {
                return Some(cached.content.clone());
            }

            // Cache miss - capture and store
            if let Ok(content) = Tmux::capture_pane(&id, PREVIEW_LINES, false) {
                self.pane_content_cache.insert(
                    id.clone(),
                    PaneContentCache {
                        content: content.clone(),
                        captured_at: std::time::Instant::now(),
                    },
                );
                Some(content)
            } else {
                None
            }
        });
    }

    /// Get or capture session panes for preview (with caching)
    pub fn get_or_capture_session_panes(&mut self, session_name: &str) {
        use std::time::Instant;

        // Check if already cached
        if self.session_preview_cache.contains_key(session_name) {
            return;
        }

        // Capture panes
        match Tmux::capture_session_panes(session_name) {
            Ok(panes) => {
                self.session_preview_cache.insert(
                    session_name.to_string(),
                    SessionPreviewData {
                        panes,
                        captured_at: Instant::now(),
                    },
                );
            }
            Err(e) => {
                // Log error but don't crash
                eprintln!("Failed to capture session {}: {}", session_name, e);
                // Insert empty cache entry to avoid repeated failures
                self.session_preview_cache.insert(
                    session_name.to_string(),
                    SessionPreviewData {
                        panes: vec![],
                        captured_at: Instant::now(),
                    },
                );
            }
        }
    }

    /// Clear session preview cache for a specific session
    pub fn clear_session_cache(&mut self, session_name: &str) {
        self.session_preview_cache.remove(session_name);
    }

    /// Clear all session preview caches
    pub fn clear_all_session_caches(&mut self) {
        self.session_preview_cache.clear();
    }

    /// Clear any displayed messages
    pub fn clear_messages(&mut self) {
        self.error = None;
        self.message = None;
    }

    /// Refresh the session list (shows "Refreshed" message)
    pub fn refresh(&mut self) {
        use std::time::{Duration, Instant};

        // Request deduplication: ignore refresh if called within last 500ms
        const MIN_REFRESH_INTERVAL: Duration = Duration::from_millis(500);

        let now = Instant::now();
        if let Some(last_refresh) = self.last_refresh_time {
            if now.duration_since(last_refresh) < MIN_REFRESH_INTERVAL {
                // Too soon - ignore this refresh request
                return;
            }
        }

        self.last_refresh_time = Some(now);
        self.clear_messages();

        // Clear session preview cache for the selected session (if any)
        if let Some(Selection::Session(session_name)) = &self.selected {
            let session_name = session_name.clone();
            self.clear_session_cache(&session_name);
        } else {
            // If no specific session selected, clear all caches
            self.clear_all_session_caches();
        }

        // Clear pane content cache to force re-capture on next view
        self.pane_content_cache.clear();

        if self.refresh_sessions() {
            self.message = Some("Refreshed".to_string());
        }
    }

    /// Refresh sessions without affecting messages (for use after git operations)
    fn refresh_sessions(&mut self) -> bool {
        match Tmux::list_sessions() {
            Ok(sessions) => {
                self.sessions = sessions;
                // Ensure selected index is still valid
                let pane_count = self.visible_panes().len();
                if let Some(idx) = self.selected_index() {
                    if idx >= pane_count && pane_count > 0 {
                        self.selected = self.index_to_selection(pane_count - 1);
                    }
                }
                self.update_preview();
                true
            }
            Err(e) => {
                self.error = Some(format!("Failed to refresh: {}", e));
                false
            }
        }
    }

    // =========================================================================
    // Pane selection and navigation
    // =========================================================================

    /// Get visible panes based on current filters (show_ai_only and text filter)
    /// Returns a flat list of (session, pane) pairs
    pub fn visible_panes(&self) -> Vec<SelectedPane<'_>> {
        let mut result = Vec::new();
        let filter_lower = self.filter.to_lowercase();

        for session in &self.sessions {
            for pane in session.all_panes() {
                // Apply AI-only filter
                if self.show_ai_only && !pane.has_ai_tool() {
                    continue;
                }

                // Apply text filter
                if !self.filter.is_empty() {
                    let matches = session.name.to_lowercase().contains(&filter_lower)
                        || pane.display_path().to_lowercase().contains(&filter_lower)
                        || pane.window_name.to_lowercase().contains(&filter_lower);
                    if !matches {
                        continue;
                    }
                }

                result.push(SelectedPane { session, pane });
            }
        }

        result
    }

    /// Get visible tree items (sessions + panes) for navigation
    pub fn visible_tree_items(&self) -> Vec<TreeItem> {
        let mut items = Vec::new();
        let filter_lower = self.filter.to_lowercase();

        for session in &self.sessions {
            // Check if this session has any visible panes
            let has_visible_panes = session.all_panes().any(|pane| {
                // Apply AI-only filter
                if self.show_ai_only && !pane.has_ai_tool() {
                    return false;
                }

                // Apply text filter
                if !self.filter.is_empty() {
                    let matches = session.name.to_lowercase().contains(&filter_lower)
                        || pane.display_path().to_lowercase().contains(&filter_lower)
                        || pane.window_name.to_lowercase().contains(&filter_lower);
                    return matches;
                }

                true
            });

            if !has_visible_panes {
                continue;
            }

            // Add session header
            items.push(TreeItem::Session {
                name: session.name.clone(),
                attached: session.attached,
            });

            // Add visible panes
            for pane in session.all_panes() {
                // Apply AI-only filter
                if self.show_ai_only && !pane.has_ai_tool() {
                    continue;
                }

                // Apply text filter
                if !self.filter.is_empty() {
                    let matches = session.name.to_lowercase().contains(&filter_lower)
                        || pane.display_path().to_lowercase().contains(&filter_lower)
                        || pane.window_name.to_lowercase().contains(&filter_lower);
                    if !matches {
                        continue;
                    }
                }

                items.push(TreeItem::Pane {
                    id: pane.id.clone(),
                    session_name: session.name.clone(),
                    window_index: pane.window_index,
                    pane_index: pane.pane_index,
                });
            }
        }

        items
    }

    /// Get flat index from Selection (temporary bridge for migration)
    fn selection_to_index(&self, selection: &Selection) -> Option<usize> {
        match selection {
            Selection::Pane(pane_id) => {
                let visible = self.visible_panes();
                visible.iter().position(|sp| sp.pane.id == *pane_id)
            }
            Selection::Session(_) => {
                // Sessions don't map to pane indices yet
                None
            }
        }
    }

    /// Get Selection from flat index (temporary bridge for migration)
    fn index_to_selection(&self, index: usize) -> Option<Selection> {
        let visible = self.visible_panes();
        visible.get(index).map(|sp| Selection::Pane(sp.pane.id.clone()))
    }

    /// Get currently selected flat index (temporary bridge)
    fn selected_index(&self) -> Option<usize> {
        self.selected.as_ref().and_then(|sel| self.selection_to_index(sel))
    }

    /// Get the currently selected pane with its session context
    pub fn selected_pane(&self) -> Option<SelectedPane<'_>> {
        match &self.selected {
            Some(Selection::Pane(pane_id)) => {
                let visible = self.visible_panes();
                visible.into_iter().find(|sp| sp.pane.id == *pane_id)
            }
            Some(Selection::Session(_)) => None,
            None => None,
        }
    }

    /// Select the first visible item (used during initialization)
    fn select_first_item(&mut self) {
        let items = self.visible_tree_items();
        if let Some(first) = items.first() {
            self.selected = Some(match first {
                TreeItem::Session { name, .. } => Selection::Session(name.clone()),
                TreeItem::Pane { id, .. } => Selection::Pane(id.clone()),
            });
        }
    }

    /// Move selection up (tree-based navigation)
    pub fn select_prev(&mut self) {
        let items = self.visible_tree_items();
        if items.is_empty() {
            return;
        }

        // Find current position in tree
        let current_idx = match &self.selected {
            Some(Selection::Session(name)) => {
                items.iter().position(|item| {
                    matches!(item, TreeItem::Session { name: n, .. } if n == name)
                })
            }
            Some(Selection::Pane(id)) => {
                items.iter().position(|item| {
                    matches!(item, TreeItem::Pane { id: i, .. } if i == id)
                })
            }
            None => None,
        };

        let next_idx = match current_idx {
            Some(idx) if idx > 0 => idx - 1,
            None if !items.is_empty() => 0, // No selection, go to first item
            _ => return, // Already at top
        };

        // Update selection based on new position
        self.selected = Some(match &items[next_idx] {
            TreeItem::Session { name, .. } => Selection::Session(name.clone()),
            TreeItem::Pane { id, .. } => Selection::Pane(id.clone()),
        });

        self.update_preview();
    }

    /// Move selection down (tree-based navigation)
    pub fn select_next(&mut self) {
        let items = self.visible_tree_items();
        if items.is_empty() {
            return;
        }

        // Find current position in tree
        let current_idx = match &self.selected {
            Some(Selection::Session(name)) => {
                items.iter().position(|item| {
                    matches!(item, TreeItem::Session { name: n, .. } if n == name)
                })
            }
            Some(Selection::Pane(id)) => {
                items.iter().position(|item| {
                    matches!(item, TreeItem::Pane { id: i, .. } if i == id)
                })
            }
            None => None,
        };

        let next_idx = match current_idx {
            Some(idx) if idx + 1 < items.len() => idx + 1,
            None if !items.is_empty() => 0, // No selection, go to first item
            _ => return, // Already at bottom
        };

        // Update selection based on new position
        self.selected = Some(match &items[next_idx] {
            TreeItem::Session { name, .. } => Selection::Session(name.clone()),
            TreeItem::Pane { id, .. } => Selection::Pane(id.clone()),
        });

        self.update_preview();
    }

    /// Switch to the selected pane
    pub fn switch_to_selected(&mut self) {
        self.clear_messages();
        if let Some(sp) = self.selected_pane() {
            let target = sp.tmux_target();
            match Tmux::switch_to_pane(&target) {
                Ok(_) => {
                    self.should_quit = true;
                }
                Err(e) => {
                    self.error = Some(format!("Failed to switch: {}", e));
                }
            }
        }
    }

    /// Toggle the AI-only filter
    pub fn toggle_ai_only_filter(&mut self) {
        self.show_ai_only = !self.show_ai_only;
        // Reset selection when filter changes
        self.selected = self.index_to_selection(0);
        self.update_preview();
    }

    // =========================================================================
    // Action menu
    // =========================================================================

    /// Enter the action menu for the selected item (session or pane)
    pub fn enter_action_menu(&mut self) {
        self.clear_messages();
        if self.selected.is_some() {
            self.compute_actions();
            self.mode = Mode::ActionMenu;
        }
    }

    /// Move to next action in the action menu
    pub fn select_next_action(&mut self) {
        if !self.available_actions.is_empty() {
            self.selected_action = (self.selected_action + 1) % self.available_actions.len();
        }
    }

    /// Move to previous action in the action menu
    pub fn select_prev_action(&mut self) {
        if !self.available_actions.is_empty() {
            if self.selected_action == 0 {
                self.selected_action = self.available_actions.len() - 1;
            } else {
                self.selected_action -= 1;
            }
        }
    }

    /// Execute the currently selected action from the action menu
    pub fn execute_selected_action(&mut self) {
        if let Some(action) = self.available_actions.get(self.selected_action).cloned() {
            if action.requires_confirmation() {
                self.pending_action = Some(action);
                self.mode = Mode::ConfirmAction;
            } else {
                // execute_action handles its own mode transitions
                self.execute_action(action);
            }
        }
    }

    /// Compute available actions for the selected item (session or pane)
    fn compute_actions(&mut self) {
        // For session selection, provide session-specific actions
        if let Some(Selection::Session(_)) = &self.selected {
            self.available_actions = vec![
                SessionAction::Rename,
                SessionAction::Kill,
            ];
            self.pr_info = None;
            return;
        }

        // Extract data we need from the pane first to avoid borrow conflicts
        let pane_data = self.selected_pane().map(|sp| {
            (
                sp.pane.current_path.clone(),
                sp.pane.git_context.clone(),
            )
        });

        let Some((working_dir, git_context)) = pane_data else {
            self.available_actions = vec![];
            self.pr_info = None;
            return;
        };

        let mut actions = vec![SessionAction::SwitchTo];

        // Reset PR info
        self.pr_info = None;

        // Add git actions if applicable
        if let Some(ref git) = git_context {
            // New worktree: available for any git repo
            actions.push(SessionAction::NewWorktree);

            // Stage: if there are unstaged changes
            if git.has_unstaged {
                actions.push(SessionAction::Stage);
            }
            // Commit: if there are staged changes
            if git.has_staged {
                actions.push(SessionAction::Commit);
            }

            // Fetch: always available if there's a remote (safe operation)
            if git.has_remote {
                actions.push(SessionAction::Fetch);
            }

            if git.has_upstream {
                // Push: ahead > 0 (dirty state doesn't prevent pushing commits)
                if git.ahead > 0 {
                    actions.push(SessionAction::Push);
                }
                // Pull: behind > 0 and clean (dirty state can cause merge conflicts)
                if git.behind > 0 && !git.is_dirty() {
                    actions.push(SessionAction::Pull);
                }

                // PR actions: upstream exists, gh available, GitHub remote, not on default branch
                if git::is_gh_available() && git::is_github_remote(&working_dir) {
                    // Check if not on default branch
                    if let Some(default_branch) = git::get_default_branch(&working_dir) {
                        if git.branch != default_branch {
                            // Check if PR already exists for this branch
                            let pr_info = git::get_pull_request_info(&working_dir);
                            if let Some(ref info) = pr_info {
                                if info.state == "OPEN" {
                                    actions.push(SessionAction::ViewPullRequest);
                                    actions.push(SessionAction::ClosePullRequest);
                                    actions.push(SessionAction::MergePullRequest);
                                    actions.push(SessionAction::MergePullRequestAndClose);
                                } else {
                                    // PR exists but is CLOSED or MERGED - can create a new one
                                    actions.push(SessionAction::CreatePullRequest);
                                }
                            } else {
                                // No PR exists, offer to create one
                                actions.push(SessionAction::CreatePullRequest);
                            }
                            // Store PR info for UI display
                            self.pr_info = pr_info;
                        }
                    }
                }
            } else if git.has_remote {
                // No upstream but remote exists - offer to push and set upstream
                actions.push(SessionAction::PushSetUpstream);
            }
        }

        actions.push(SessionAction::Kill);

        // Add worktree deletion option if this is a worktree
        if let Some(ref git) = git_context {
            if git.is_worktree {
                actions.push(SessionAction::KillAndDeleteWorktree);
            }
        }

        self.available_actions = actions;
        self.selected_action = 0;
    }

    // =========================================================================
    // Action execution
    // =========================================================================

    /// Start the kill confirmation flow (direct kill without action menu)
    pub fn start_kill(&mut self) {
        self.clear_messages();
        if self.selected_pane().is_some() {
            self.pending_action = Some(SessionAction::Kill);
            self.mode = Mode::ConfirmAction;
        }
    }

    /// Confirm and execute the pending action
    pub fn confirm_action(&mut self) {
        if let Some(action) = self.pending_action.take() {
            self.execute_action(action);
        }
        self.mode = Mode::Normal;
    }

    /// Execute an action on the selected item (session or pane)
    fn execute_action(&mut self, action: SessionAction) {
        // Handle session-level actions
        if let Some(Selection::Session(session_name)) = &self.selected {
            let session_name = session_name.clone();
            match action {
                SessionAction::Rename => {
                    self.mode = Mode::Rename {
                        old_name: session_name.clone(),
                        new_name: session_name,
                    };
                }
                SessionAction::Kill => {
                    match Tmux::kill_session(&session_name) {
                        Ok(_) => {
                            self.refresh_sessions();
                            self.message = Some(format!("Killed session '{}'", session_name));
                        }
                        Err(e) => self.error = Some(format!("Failed to kill: {}", e)),
                    }
                    self.mode = Mode::Normal;
                }
                _ => {
                    // Other actions don't apply to sessions
                    self.mode = Mode::Normal;
                }
            }
            return;
        }

        // Handle pane-level actions
        let Some(sp) = self.selected_pane() else {
            self.mode = Mode::Normal;
            return;
        };
        let target = sp.tmux_target();
        let session_name = sp.session.name.clone();
        let working_directory = sp.pane.current_path.clone();
        let git_context = sp.pane.git_context.clone();

        match action {
            SessionAction::SwitchTo => {
                match Tmux::switch_to_pane(&target) {
                    Ok(_) => self.should_quit = true,
                    Err(e) => self.error = Some(format!("Failed to switch: {}", e)),
                }
                self.mode = Mode::Normal;
            }
            SessionAction::Rename => {
                self.mode = Mode::Rename {
                    old_name: session_name.clone(),
                    new_name: session_name,
                };
            }
            SessionAction::Stage => {
                match GitContext::stage_all(&working_directory) {
                    Ok(_) => {
                        self.refresh_sessions();
                        self.message = Some("Staged all changes".to_string());
                    }
                    Err(e) => self.error = Some(format!("Stage failed: {}", e)),
                }
                self.mode = Mode::Normal;
            }
            SessionAction::Commit => {
                self.mode = Mode::Commit {
                    message: String::new(),
                };
            }
            SessionAction::Push => {
                match GitContext::push(&working_directory) {
                    Ok(_) => {
                        self.refresh_sessions();
                        self.message = Some("Pushed to remote".to_string());
                    }
                    Err(e) => self.error = Some(format!("Push failed: {}", e)),
                }
                self.mode = Mode::Normal;
            }
            SessionAction::PushSetUpstream => {
                match GitContext::push_set_upstream(&working_directory) {
                    Ok(_) => {
                        self.refresh_sessions();
                        self.message = Some("Pushed and set upstream".to_string());
                    }
                    Err(e) => self.error = Some(format!("Push failed: {}", e)),
                }
                self.mode = Mode::Normal;
            }
            SessionAction::Fetch => {
                match GitContext::fetch(&working_directory) {
                    Ok(_) => {
                        self.refresh_sessions();
                        self.message = Some("Fetched from remote".to_string());
                    }
                    Err(e) => self.error = Some(format!("Fetch failed: {}", e)),
                }
                self.mode = Mode::Normal;
            }
            SessionAction::Pull => {
                match GitContext::pull(&working_directory) {
                    Ok(_) => {
                        self.refresh_sessions();
                        self.message = Some("Pulled from remote".to_string());
                    }
                    Err(e) => self.error = Some(format!("Pull failed: {}", e)),
                }
                self.mode = Mode::Normal;
            }
            SessionAction::CreatePullRequest => {
                self.start_create_pull_request();
            }
            SessionAction::ViewPullRequest => {
                match git::view_pull_request(&working_directory) {
                    Ok(_) => {
                        self.message = Some("Opened PR in browser".to_string());
                    }
                    Err(e) => self.error = Some(format!("Failed to open PR: {}", e)),
                }
                self.mode = Mode::Normal;
            }
            SessionAction::ClosePullRequest => {
                match git::close_pull_request(&working_directory) {
                    Ok(_) => {
                        self.message = Some("Closed pull request".to_string());
                    }
                    Err(e) => self.error = Some(format!("Failed to close PR: {}", e)),
                }
                self.mode = Mode::Normal;
            }
            SessionAction::MergePullRequest => {
                match git::merge_pull_request(&working_directory, false) {
                    Ok(_) => {
                        self.refresh_sessions();
                        self.message = Some("Merged pull request".to_string());
                    }
                    Err(e) => self.error = Some(format!("Failed to merge PR: {}", e)),
                }
                self.mode = Mode::Normal;
            }
            SessionAction::MergePullRequestAndClose => {
                let is_worktree = git_context.as_ref().map(|g| g.is_worktree).unwrap_or(false);

                // Step 1: Merge PR
                match git::merge_pull_request(&working_directory, false) {
                    Ok(_) => {
                        // Step 2: Delete worktree if applicable
                        if is_worktree {
                            if let Err(e) = GitContext::delete_worktree(&working_directory, true) {
                                self.error =
                                    Some(format!("PR merged but failed to delete worktree: {}", e));
                                self.mode = Mode::Normal;
                                return;
                            }
                        }

                        // Step 3: Kill the session
                        match Tmux::kill_session(&session_name) {
                            Ok(_) => {
                                self.refresh_sessions();
                                self.message = Some(if is_worktree {
                                    "Merged PR, removed worktree, and closed session".to_string()
                                } else {
                                    "Merged PR and closed session".to_string()
                                });
                            }
                            Err(e) => {
                                self.refresh_sessions();
                                self.error =
                                    Some(format!("PR merged but failed to kill session: {}", e));
                            }
                        }
                    }
                    Err(e) => self.error = Some(format!("Failed to merge PR: {}", e)),
                }
                self.mode = Mode::Normal;
            }
            SessionAction::Kill => {
                match Tmux::kill_session(&session_name) {
                    Ok(_) => {
                        self.refresh_sessions();
                        self.message = Some(format!("Killed session '{}'", session_name));
                    }
                    Err(e) => self.error = Some(format!("Failed to kill: {}", e)),
                }
                self.mode = Mode::Normal;
            }
            SessionAction::NewWorktree => {
                self.start_new_worktree();
            }
            SessionAction::KillAndDeleteWorktree => {
                // First delete the worktree
                match GitContext::delete_worktree(&working_directory, false) {
                    Ok(_) => {
                        // Then kill the session
                        match Tmux::kill_session(&session_name) {
                            Ok(_) => {
                                self.refresh_sessions();
                                self.message = Some(format!(
                                    "Deleted worktree and killed session '{}'",
                                    session_name
                                ));
                            }
                            Err(e) => {
                                self.refresh_sessions();
                                self.error = Some(format!(
                                    "Worktree deleted but failed to kill session: {}",
                                    e
                                ));
                            }
                        }
                    }
                    Err(e) => self.error = Some(format!("Failed to delete worktree: {}", e)),
                }
                self.mode = Mode::Normal;
            }
        }
    }

    // =========================================================================
    // Dialog flows: Rename
    // =========================================================================

    /// Start the rename flow (renames the session)
    pub fn start_rename(&mut self) {
        self.clear_messages();
        if let Some(sp) = self.selected_pane() {
            self.mode = Mode::Rename {
                old_name: sp.session.name.clone(),
                new_name: sp.session.name.clone(),
            };
        }
    }

    /// Confirm and execute session rename
    pub fn confirm_rename(&mut self) {
        if let Mode::Rename {
            ref old_name,
            ref new_name,
        } = self.mode
        {
            let old = old_name.clone();
            let new = new_name.clone();

            if old == new {
                self.mode = Mode::Normal;
                return;
            }

            match Tmux::rename_session(&old, &new) {
                Ok(_) => {
                    self.refresh_sessions();
                    self.message = Some(format!("Renamed '{}' to '{}'", old, new));
                }
                Err(e) => {
                    self.error = Some(format!("Failed to rename: {}", e));
                }
            }
        }
        self.mode = Mode::Normal;
    }

    // =========================================================================
    // Dialog flows: Commit
    // =========================================================================

    /// Confirm and execute the commit
    pub fn confirm_commit(&mut self) {
        if let Mode::Commit { ref message } = self.mode {
            if message.trim().is_empty() {
                self.error = Some("Commit message cannot be empty".to_string());
                self.mode = Mode::Normal;
                return;
            }

            if let Some(sp) = self.selected_pane() {
                let path = sp.pane.current_path.clone();
                let msg = message.clone();
                match GitContext::commit(&path, &msg) {
                    Ok(_) => {
                        self.refresh_sessions();
                        self.message = Some("Committed changes".to_string());
                    }
                    Err(e) => self.error = Some(format!("Commit failed: {}", e)),
                }
            }
        }
        self.mode = Mode::Normal;
    }

    // =========================================================================
    // Dialog flows: New Session
    // =========================================================================

    /// Start the new session flow
    pub fn start_new_session(&mut self) {
        self.clear_messages();
        // Default to current directory
        let default_path = std::env::current_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "~".to_string());

        // Get initial path suggestions
        let completion = crate::completion::complete_path(&default_path);

        self.mode = Mode::NewSession {
            name: String::new(),
            path: default_path,
            field: NewSessionField::Name,
            path_suggestions: completion.suggestions,
            path_selected: None,
        };
    }

    /// Create the new session
    pub fn confirm_new_session(&mut self, start_claude: bool) {
        if let Mode::NewSession {
            ref name, ref path, ..
        } = self.mode
        {
            if name.is_empty() {
                self.error = Some("Session name cannot be empty".to_string());
                self.mode = Mode::Normal;
                return;
            }

            let session_name = name.clone();
            let session_path = expand_path(path);

            match Tmux::new_session(&session_name, &session_path, start_claude) {
                Ok(_) => {
                    self.refresh_sessions();
                    self.message = Some(format!("Created session '{}'", session_name));
                }
                Err(e) => {
                    self.error = Some(format!("Failed to create session: {}", e));
                }
            }
        }
        self.mode = Mode::Normal;
    }

    // =========================================================================
    // Dialog flows: New Worktree
    // =========================================================================

    /// Start the new worktree flow
    pub fn start_new_worktree(&mut self) {
        self.clear_messages();
        let Some(sp) = self.selected_pane() else {
            return;
        };

        // Get the repo path (use main repo if this is a worktree)
        let source_repo = if let Some(ref git) = sp.pane.git_context {
            if git.is_worktree {
                git.main_repo_path
                    .clone()
                    .unwrap_or_else(|| sp.pane.current_path.clone())
            } else {
                sp.pane.current_path.clone()
            }
        } else {
            return; // Not a git repo
        };

        // Get list of branches
        let all_branches = match GitContext::list_branches(&source_repo) {
            Ok(branches) => branches,
            Err(e) => {
                self.error = Some(format!("Failed to list branches: {}", e));
                return;
            }
        };

        self.mode = Mode::NewWorktree {
            source_repo,
            all_branches,
            branch_input: String::new(),
            selected_branch: None,
            worktree_path: String::new(),
            session_name: String::new(),
            field: NewWorktreeField::Branch,
            path_suggestions: Vec::new(),
            path_selected: None,
        };
    }

    /// Get filtered branches based on current input
    pub fn filtered_branches(&self) -> Vec<&str> {
        if let Mode::NewWorktree {
            ref all_branches,
            ref branch_input,
            ..
        } = self.mode
        {
            if branch_input.is_empty() {
                all_branches.iter().map(|s| s.as_str()).collect()
            } else {
                let input_lower = branch_input.to_lowercase();
                all_branches
                    .iter()
                    .filter(|b| b.to_lowercase().contains(&input_lower))
                    .map(|s| s.as_str())
                    .collect()
            }
        } else {
            vec![]
        }
    }

    /// Update suggestions when branch input changes
    pub fn update_worktree_suggestions(&mut self) {
        if let Mode::NewWorktree {
            ref source_repo,
            ref all_branches,
            ref branch_input,
            ref mut selected_branch,
            ref mut worktree_path,
            ref mut session_name,
            ..
        } = self.mode
        {
            // Filter branches
            let filtered: Vec<&str> = if branch_input.is_empty() {
                all_branches.iter().map(|s| s.as_str()).collect()
            } else {
                let input_lower = branch_input.to_lowercase();
                all_branches
                    .iter()
                    .filter(|b| b.to_lowercase().contains(&input_lower))
                    .map(|s| s.as_str())
                    .collect()
            };

            // Update selected branch
            if filtered.is_empty() {
                *selected_branch = None;
            } else if let Some(idx) = *selected_branch {
                if idx >= filtered.len() {
                    *selected_branch = Some(filtered.len() - 1);
                }
            }

            // Auto-update path and session name based on branch input
            let branch_for_path = if let Some(idx) = *selected_branch {
                filtered.get(idx).copied().unwrap_or(branch_input.as_str())
            } else {
                branch_input.as_str()
            };

            if !branch_for_path.is_empty() {
                *worktree_path = default_worktree_path(source_repo, branch_for_path)
                    .to_string_lossy()
                    .to_string();
                // Session name: repo-name + branch suffix
                let repo_name = source_repo
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("repo");
                let branch_suffix = sanitize_for_session_name(branch_for_path);
                *session_name = format!("{}-{}", repo_name, branch_suffix);
            }
        }
    }

    /// Create the new worktree and session
    pub fn confirm_new_worktree(&mut self) {
        let (source_repo, all_branches, branch_input, selected_branch, worktree_path, session_name) =
            if let Mode::NewWorktree {
                ref source_repo,
                ref all_branches,
                ref branch_input,
                selected_branch,
                ref worktree_path,
                ref session_name,
                ..
            } = self.mode
            {
                (
                    source_repo.clone(),
                    all_branches.clone(),
                    branch_input.clone(),
                    selected_branch,
                    worktree_path.clone(),
                    session_name.clone(),
                )
            } else {
                return;
            };

        // Validate inputs
        if branch_input.is_empty() && selected_branch.is_none() {
            self.error = Some("Branch name cannot be empty".to_string());
            self.mode = Mode::Normal;
            return;
        }

        if session_name.is_empty() {
            self.error = Some("Session name cannot be empty".to_string());
            self.mode = Mode::Normal;
            return;
        }

        if worktree_path.is_empty() {
            self.error = Some("Worktree path cannot be empty".to_string());
            self.mode = Mode::Normal;
            return;
        }

        // Determine if this is a new branch or existing
        let filtered: Vec<&str> = if branch_input.is_empty() {
            all_branches.iter().map(|s| s.as_str()).collect()
        } else {
            let input_lower = branch_input.to_lowercase();
            all_branches
                .iter()
                .filter(|b| b.to_lowercase().contains(&input_lower))
                .map(|s| s.as_str())
                .collect()
        };

        let (branch_name, is_new_branch) = if let Some(idx) = selected_branch {
            // User selected an existing branch
            (
                filtered
                    .get(idx)
                    .copied()
                    .unwrap_or(&branch_input)
                    .to_string(),
                false,
            )
        } else if all_branches.iter().any(|b| b == &branch_input) {
            // Exact match with existing branch
            (branch_input.clone(), false)
        } else {
            // New branch
            (branch_input.clone(), true)
        };

        let worktree_path_buf = expand_path(&worktree_path);

        // Create the worktree
        match GitContext::create_worktree(
            &source_repo,
            &worktree_path_buf,
            &branch_name,
            is_new_branch,
        ) {
            Ok(_) => {
                // Create the session
                match Tmux::new_session(&session_name, &worktree_path_buf, true) {
                    Ok(_) => {
                        self.refresh_sessions();
                        self.message = Some(format!(
                            "Created worktree '{}' and session '{}'",
                            branch_name, session_name
                        ));
                    }
                    Err(e) => {
                        self.error = Some(format!(
                            "Worktree created but session creation failed: {}",
                            e
                        ));
                    }
                }
            }
            Err(e) => {
                self.error = Some(format!("Failed to create worktree: {}", e));
            }
        }

        self.mode = Mode::Normal;
    }

    // =========================================================================
    // Dialog flows: Create Pull Request
    // =========================================================================

    /// Start the create pull request flow
    pub fn start_create_pull_request(&mut self) {
        self.clear_messages();
        let Some(sp) = self.selected_pane() else {
            return;
        };

        let path = &sp.pane.current_path;
        let base_branch = git::get_default_branch(path).unwrap_or_else(|| "main".to_string());

        self.mode = Mode::CreatePullRequest {
            title: String::new(),
            body: String::new(),
            base_branch,
            field: CreatePullRequestField::Title,
        };
    }

    /// Confirm and execute PR creation
    pub fn confirm_create_pull_request(&mut self) {
        let (title, body, base_branch) = if let Mode::CreatePullRequest {
            ref title,
            ref body,
            ref base_branch,
            ..
        } = self.mode
        {
            (title.clone(), body.clone(), base_branch.clone())
        } else {
            self.mode = Mode::Normal;
            return;
        };

        if title.trim().is_empty() {
            self.error = Some("PR title cannot be empty".to_string());
            self.mode = Mode::Normal;
            return;
        }

        if let Some(sp) = self.selected_pane() {
            let path = sp.pane.current_path.clone();
            match git::create_pull_request(&path, &title, &body, &base_branch) {
                Ok(result) => {
                    self.message = Some(format!("Created PR: {}", result.url));
                }
                Err(e) => {
                    self.error = Some(format!("Failed to create PR: {}", e));
                }
            }
        }

        self.mode = Mode::Normal;
    }

    // =========================================================================
    // Filter mode
    // =========================================================================

    /// Start filter mode
    pub fn start_filter(&mut self) {
        self.clear_messages();
        self.mode = Mode::Filter {
            input: self.filter.clone(),
        };
    }

    /// Apply filter and return to normal mode
    pub fn apply_filter(&mut self) {
        if let Mode::Filter { ref input } = self.mode {
            self.filter = input.clone();
            self.selected = self.index_to_selection(0); // Reset selection when filter changes
        }
        self.mode = Mode::Normal;
        self.update_preview();
    }

    /// Clear the filter
    pub fn clear_filter(&mut self) {
        self.filter.clear();
        self.selected = self.index_to_selection(0);
    }

    /// Show help
    pub fn show_help(&mut self) {
        self.clear_messages();
        self.mode = Mode::Help;
    }

    /// Cancel current mode and return to normal
    pub fn cancel(&mut self) {
        self.pending_action = None;
        self.pr_info = None;
        self.mode = Mode::Normal;
    }

    // =========================================================================
    // Status and statistics
    // =========================================================================

    /// Count panes by status (only panes with AI tools)
    pub fn status_counts(&self) -> (usize, usize, usize) {
        use crate::detection::ToolStatus;

        let mut working = 0;
        let mut waiting = 0;
        let mut idle = 0;

        for session in &self.sessions {
            for pane in session.all_panes() {
                if let Some(tool) = &pane.detected_tool {
                    match tool.status {
                        ToolStatus::Working => working += 1,
                        ToolStatus::WaitingInput => waiting += 1,
                        ToolStatus::Idle => idle += 1,
                        ToolStatus::Unknown => {}
                    }
                }
            }
        }

        (working, waiting, idle)
    }

    /// Count total panes and total sessions
    pub fn total_counts(&self) -> (usize, usize) {
        let total_sessions = self.sessions.len();
        let total_panes: usize = self.sessions.iter().map(|s| s.pane_count()).sum();
        (total_sessions, total_panes)
    }

    // =========================================================================
    // Path completion methods
    // =========================================================================

    /// Update path suggestions for NewSession mode
    pub fn update_new_session_path_suggestions(&mut self) {
        if let Mode::NewSession {
            ref path,
            ref mut path_suggestions,
            ref mut path_selected,
            ..
        } = self.mode
        {
            let completion = crate::completion::complete_path(path);
            *path_suggestions = completion.suggestions;
            // Reset selection if it's out of bounds
            if let Some(idx) = *path_selected {
                if idx >= path_suggestions.len() {
                    *path_selected = if path_suggestions.is_empty() {
                        None
                    } else {
                        Some(path_suggestions.len() - 1)
                    };
                }
            }
        }
    }

    /// Update path suggestions for NewWorktree mode
    pub fn update_worktree_path_suggestions(&mut self) {
        if let Mode::NewWorktree {
            ref worktree_path,
            ref mut path_suggestions,
            ref mut path_selected,
            ..
        } = self.mode
        {
            let completion = crate::completion::complete_path(worktree_path);
            *path_suggestions = completion.suggestions;
            // Reset selection if it's out of bounds
            if let Some(idx) = *path_selected {
                if idx >= path_suggestions.len() {
                    *path_selected = if path_suggestions.is_empty() {
                        None
                    } else {
                        Some(path_suggestions.len() - 1)
                    };
                }
            }
        }
    }

    /// Select previous path suggestion in NewSession mode
    pub fn select_prev_new_session_path(&mut self) {
        if let Mode::NewSession {
            ref path_suggestions,
            ref mut path_selected,
            ..
        } = self.mode
        {
            if path_suggestions.is_empty() {
                return;
            }
            *path_selected = Some(
                path_selected
                    .map(|i| {
                        if i == 0 {
                            path_suggestions.len() - 1
                        } else {
                            i - 1
                        }
                    })
                    .unwrap_or(path_suggestions.len() - 1),
            );
        }
    }

    /// Select next path suggestion in NewSession mode
    pub fn select_next_new_session_path(&mut self) {
        if let Mode::NewSession {
            ref path_suggestions,
            ref mut path_selected,
            ..
        } = self.mode
        {
            if path_suggestions.is_empty() {
                return;
            }
            *path_selected = Some(
                path_selected
                    .map(|i| (i + 1) % path_suggestions.len())
                    .unwrap_or(0),
            );
        }
    }

    /// Accept the current path completion in NewSession mode
    pub fn accept_new_session_path_completion(&mut self) {
        if let Mode::NewSession {
            ref mut path,
            ref path_suggestions,
            ref mut path_selected,
            ..
        } = self.mode
        {
            // If a suggestion is selected, use it
            if let Some(idx) = *path_selected {
                if let Some(suggestion) = path_suggestions.get(idx) {
                    *path = suggestion.clone();
                    *path_selected = None;
                }
            } else if let Some(first) = path_suggestions.first() {
                // Otherwise use the first suggestion (ghost text)
                *path = first.clone();
            }
        }
        // Update suggestions after accepting
        self.update_new_session_path_suggestions();
    }

    /// Select previous path suggestion in NewWorktree mode
    pub fn select_prev_worktree_path(&mut self) {
        if let Mode::NewWorktree {
            ref path_suggestions,
            ref mut path_selected,
            ..
        } = self.mode
        {
            if path_suggestions.is_empty() {
                return;
            }
            *path_selected = Some(
                path_selected
                    .map(|i| {
                        if i == 0 {
                            path_suggestions.len() - 1
                        } else {
                            i - 1
                        }
                    })
                    .unwrap_or(path_suggestions.len() - 1),
            );
        }
    }

    /// Select next path suggestion in NewWorktree mode
    pub fn select_next_worktree_path(&mut self) {
        if let Mode::NewWorktree {
            ref path_suggestions,
            ref mut path_selected,
            ..
        } = self.mode
        {
            if path_suggestions.is_empty() {
                return;
            }
            *path_selected = Some(
                path_selected
                    .map(|i| (i + 1) % path_suggestions.len())
                    .unwrap_or(0),
            );
        }
    }

    /// Accept the current path completion in NewWorktree mode
    pub fn accept_worktree_path_completion(&mut self) {
        if let Mode::NewWorktree {
            ref mut worktree_path,
            ref path_suggestions,
            ref mut path_selected,
            ..
        } = self.mode
        {
            // If a suggestion is selected, use it
            if let Some(idx) = *path_selected {
                if let Some(suggestion) = path_suggestions.get(idx) {
                    *worktree_path = suggestion.clone();
                    *path_selected = None;
                }
            } else if let Some(first) = path_suggestions.first() {
                // Otherwise use the first suggestion (ghost text)
                *worktree_path = first.clone();
            }
        }
        // Update suggestions after accepting
        self.update_worktree_path_suggestions();
    }

    /// Accept the current branch completion in NewWorktree mode
    pub fn accept_branch_completion(&mut self) {
        let selected_branch_name = if let Mode::NewWorktree {
            ref all_branches,
            ref branch_input,
            selected_branch,
            ..
        } = self.mode
        {
            // Get filtered branches
            let filtered: Vec<&str> = if branch_input.is_empty() {
                all_branches.iter().map(|s| s.as_str()).collect()
            } else {
                let input_lower = branch_input.to_lowercase();
                all_branches
                    .iter()
                    .filter(|b| b.to_lowercase().contains(&input_lower))
                    .map(|s| s.as_str())
                    .collect()
            };

            // Get the branch to accept
            if let Some(idx) = selected_branch {
                filtered.get(idx).map(|s| s.to_string())
            } else {
                filtered.first().map(|s| s.to_string())
            }
        } else {
            None
        };

        // Now update the branch_input with the selected branch
        if let Some(branch_name) = selected_branch_name {
            if let Mode::NewWorktree {
                ref mut branch_input,
                ref mut selected_branch,
                ..
            } = self.mode
            {
                *branch_input = branch_name;
                *selected_branch = None;
            }
            self.update_worktree_suggestions();
        }
    }

    // =========================================================================
    // Scroll/list computation
    // =========================================================================

    /// Compute the flat list index for the current selection.
    ///
    /// The list has a complex structure where the selected pane expands
    /// to show metadata and action items. This method computes the index
    /// into the flat list of rendered items.
    pub fn compute_flat_list_index(&self) -> usize {
        let pane_count = self.visible_panes().len();
        if pane_count == 0 {
            return 0;
        }

        let selected_idx = self.selected_index().unwrap_or(0);

        match self.mode {
            Mode::ActionMenu => {
                // Count items before selected pane (1 row each)
                let mut index = selected_idx;

                // Add 1 for the selected pane row itself
                index += 1;

                // Add 1 for metadata row (always present when expanded)
                index += 1;

                // Add 1 for git info row if present
                if self
                    .selected_pane()
                    .is_some_and(|sp| sp.pane.git_context.is_some())
                {
                    index += 1;

                    // Add 1 for PR info row if present
                    if self.pr_info.is_some() {
                        index += 1;
                    }
                }

                // Add 1 for separator
                index += 1;

                // Add selected_action to get to the highlighted action
                index += self.selected_action;

                index
            }
            _ => {
                // In non-ActionMenu modes, just the pane index
                selected_idx
            }
        }
    }

    /// Compute the total number of items in the rendered list.
    ///
    /// This accounts for the expanded content when in ActionMenu mode.
    pub fn compute_total_list_items(&self) -> usize {
        let pane_count = self.visible_panes().len();
        if pane_count == 0 {
            return 0;
        }

        match self.mode {
            Mode::ActionMenu => {
                // Base: one row per pane
                let mut total = pane_count;

                // Add expanded content for selected pane:
                // - 1 metadata row
                // - 1 git info row (if git context)
                // - 1 PR info row (if pr_info)
                // - 1 separator
                // - N action rows
                // - 1 end separator
                total += 1; // metadata row

                if self
                    .selected_pane()
                    .is_some_and(|sp| sp.pane.git_context.is_some())
                {
                    total += 1; // git info row
                    if self.pr_info.is_some() {
                        total += 1; // PR info row
                    }
                }

                total += 1; // separator
                total += self.available_actions.len(); // action rows
                total += 1; // end separator

                total
            }
            _ => pane_count,
        }
    }
}
