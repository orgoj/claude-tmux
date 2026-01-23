# Project Rename Checklist

This checklist guides you through completing the rename from `claude-tmux` to `tmuxclai`.

## ✅ Completed (by Claude)

These changes have been applied to the files:

- [x] **Cargo.toml** - Package name, description, authors, repository URLs
- [x] **README.md** - Complete rewrite with tmuxclai branding and vision
- [x] **CLAUDE.md** - Project Context section updated
- [x] **IDEAS.md** - Project name and references updated
- [x] **scripts/cp-bin.sh** - Binary name changed to tmuxclai
- [x] **scripts/reload-test.sh** - Binary name and comments updated
- [x] **scripts/start-test-session.sh** - Binary name and project path updated
- [x] **scripts/setup-multi-test.sh** - Project path updated

## 🔄 Your Tasks (Manual Steps)

### 1. Rename Project Directory

```bash
cd /home/michael/work/ai/TOOLS
mv claude-tmux tmuxclai
cd tmuxclai
```

### 2. Rebuild Binary

The binary name has changed from `claude-tmux` to `tmuxclai`:

```bash
cargo build --release
```

Verify the new binary exists:
```bash
ls -la target/release/tmuxclai
```

### 3. Update Git Remote

Currently pointing to fork origins. Update to your repo:

```bash
# Check current remotes
git remote -v

# Remove old remotes
git remote remove origin
git remote remove nielsgroen  # if exists

# Add new remote for tmuxclai
git remote add origin git@github.com:orgoj/tmuxclai.git

# Verify
git remote -v
```

### 4. Create GitHub Repository

1. Go to https://github.com/new
2. Repository name: `tmuxclai`
3. Description: "Universal AI-powered tmux control center"
4. Public repository
5. **Do NOT** initialize with README (we already have one)
6. Create repository

### 5. Push to New Repository

```bash
# Push all branches
git push -u origin main

# Push any other branches if needed
git branch -a  # See all branches
git push origin <branch-name>
```

### 6. Update tmux Configuration

If you have a tmux binding for claude-tmux, update it:

Edit `~/.tmux.conf`:
```bash
# OLD:
# bind-key C-c display-popup -E -w 60% -h 60% "/path/to/claude-tmux"

# NEW:
bind-key C-c display-popup -E -w 60% -h 60% "$HOME/bin/tmuxclai"
```

Reload tmux config:
```bash
tmux source-file ~/.tmux.conf
```

### 7. Install Binary (Optional)

If you want to install to ~/bin:

```bash
./scripts/cp-bin.sh
```

This will copy `target/release/tmuxclai` to `~/bin/tmuxclai`.

### 8. Update Test Sessions

Test sessions may have cached the old project path. Either:

**Option A:** Let them update naturally on next use

**Option B:** Recreate test sessions:
```bash
# Kill old sessions
tmux kill-session -t ct-test 2>/dev/null || true
tmux kill-session -t ct-multi 2>/dev/null || true

# Create new ones
./scripts/start-test-session.sh
./scripts/setup-multi-test.sh
```

### 9. Verify Everything Works

```bash
# Build and run
cargo build --release
./target/release/tmuxclai

# Test with tmux binding (Ctrl-b, Ctrl-c)
# Verify it shows your sessions correctly
```

### 10. Update Parent AI CLAUDE.md (Optional)

If you have `tmuxclai` in parent directory structure documented in `/home/michael/work/ai/CLAUDE.md`, update those references.

## 📋 Verification

After completing all steps, verify:

- [ ] Directory renamed to `tmuxclai`
- [ ] Binary builds successfully as `tmuxclai`
- [ ] Git remote points to `orgoj/tmuxclai`
- [ ] GitHub repository created
- [ ] Code pushed to new repository
- [ ] tmux binding uses new binary path
- [ ] Test sessions work correctly
- [ ] TUI launches and shows sessions

## 🎉 Done!

Once all items are checked, the rename is complete. You can now:

- Delete old `~/bin/claude-tmux` if it exists: `rm ~/bin/claude-tmux`
- Continue development with the new name
- Start working toward the vision in IDEAS.md

## 🔄 Next Steps

After successful rename:

1. Review [IDEAS.md](IDEAS.md) for the project vision
2. Check [CLAUDE.md](CLAUDE.md) for development guidelines
3. Consider first implementation tasks from the roadmap
4. Update this checklist if you find steps that should be added

---

**Note:** This is a one-time rename process. Once complete, you can delete this file.
