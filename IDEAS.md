# tmuxclai Vision & Future Ideas

## 🎯 Core Vision: Universal AI-Powered Tmux Control Center

**Current state:** Evolved from claude-tmux, now focusing on universal AI agent control
**Future vision:** Universal, highly configurable tmux session manager with multi-AI integration

### Key Divergence from Original

tmuxclai has significantly diverged from the original `claude-tmux`:
- Originally: Claude-specific tmux monitoring tool
- Now: Universal AI-powered tmux control center for all agents and workflows

---

## 🚀 Major Features Roadmap

### 1. Multi-AI Support
- **Claude Code** (current - working detection)
- **Gemini** (planned)
- **Pi** (planned)
- **Aider** (planned)
- **Any AI agent** (pluggable architecture via ToolDetector trait)
- Unified interface regardless of AI backend

### 2. Standalone Panel Architecture
- ✅ Currently: Works as tmux popup
- 🎯 Target: Standalone panel that can run independently outside tmux
- Must work both as popup AND as dedicated panel
- Central control for ALL tmux sessions from single interface

### 3. Advanced Configuration System

**Multi-level configuration hierarchy:**
```
Global config
  ↓
Project-specific config
  ↓
Agent-type config (claude/gemini/pi)
  ↓
Session-name specific config
```

**Configurable aspects:**
- Menus and commands
- Key bindings
- AI integration points
- Pipe definitions
- Filters and searches
- Visual themes

### 4. Integrated AI Processing

**AI Integration Points:**
- Screen capture → AI analysis → action
- Content extraction → AI processing → routing
- Multi-session batch operations with AI guidance
- Context-aware command suggestions

### 5. Configurable Command Pipelines

**Powerful pipe system for custom workflows:**

**Example 1: Screen → AI → Editor → Paste**
```
1. Capture screen content
2. Pipe through Claude Haiku with custom prompt
3. Open result in editor (wait for user edit)
4. Paste to selected agent(s)
```

**Example 2: Multi-session batch operation**
```
1. Select sessions via search/filter
2. Capture content from all
3. AI process each with template
4. Route results based on rules
```

**Configuration format** (conceptual):
```yaml
pipes:
  - name: "ai-screen-edit"
    steps:
      - capture: screen
      - ai: claude-haiku
        prompt: "Analyze this content..."
      - editor: wait
      - paste: selected
```

### 6. Advanced Session Management

**Features:**
- Quick control of multiple sessions simultaneously
- Search and filter across all sessions
- Batch operations (send command to multiple sessions)
- Session grouping and tagging
- Context-aware session detection

### 7. Menu System

**Fully configurable, context-aware menus:**
- Global menus (always available)
- Project-specific menus (detected by path)
- Agent-type menus (Claude vs Gemini vs Pi)
- Session-specific menus (per session name pattern)
- Dynamic menus based on session state

---

## 🎨 Architecture Implications

### Configuration Management
- Multi-level config merging
- Schema validation
- Hot reload support
- Config profiles/presets

### Plugin System
- AI backend plugins
- Tool detector plugins
- Command pipeline plugins
- Menu provider plugins

### Performance Considerations
- Efficient caching for multi-session queries
- Async operations for AI calls
- Batched tmux commands
- Smart preview updates

---

## 📝 Naming Considerations

**Requirements for new name:**
- Not Claude-specific (supports multiple AIs)
- Reflects tmux control/management aspect
- Suggests AI integration
- Conveys power/flexibility
- Easy to remember and type

**Brainstorming space:**
- [ ] TBD - to be discussed

---

## 🔮 Long-term Ideas

### Potential Extensions
- Remote tmux session management (SSH)
- Session templates and quick-start configs
- Integration with project management tools
- Export/share workflows and configs
- Community config repository
- Visual workflow builder (TUI config editor)
- Session recording and playback
- AI-driven session recommendations

### Integration Possibilities
- Git status/operations
- Docker container management
- Process monitoring
- Log analysis
- Multi-machine orchestration

---

## 📚 Documentation Needs

When project reaches vision:
- User guide for basic operations
- Configuration reference (all options)
- Pipe system guide with examples
- Plugin development guide
- AI detector development guide
- Community contributions guide

---

## ⚠️ Backward Compatibility

**DECISION: NO BACKWARD COMPATIBILITY**

This is wild development - no time for legacy baggage:
- ❌ No compatibility with original claude-tmux config
- ❌ No migration tools
- ❌ Breaking changes anytime
- ✅ Clean slate architecture
- ✅ Fast iteration without constraints

*We can always fork if someone needs the old version.*

---

*This document captures the long-term vision. Implementation will be gradual and iterative.*
*Update this document as vision evolves and ideas crystallize.*
