# Maintainer Guide: Architecture, Design & Features (`asm`)

This document describes the internal architecture, design decisions, data flows, and extension points of **Universal AI Agent Skill Manager (`asm`)** for maintainers and contributors.

---

## 1. Design Principles

1. **Pure Rust Single Binary**: Built with `ratatui`, `crossterm`, `clap`, `serde`, `walkdir`, `fuzzy-matcher`, and `chrono` — zero external runtime dependencies (shelling out only to `git` for remote/local Git sync and `cmd /C mklink /J` on Windows when unprivileged).
2. **Testability via Dependency-Injected Paths**: All filesystem roots (`config_dir`, `cache_dir`, `project_root`) flow through `AppPaths` (`src/paths.rs`). Production code uses `AppPaths::discover()`, while tests use `AppPaths::with_roots(...)` with `tempfile::TempDir` so tests never touch `~/.config/asm`.
3. **Non-Destructive State & Source Protection**:
   - Original skill sources are strictly read-only during deployment, toggling, migration, and removal.
   - Disabling a `Symlink` deployment unlinks the symlink while preserving its metadata in the manifest.
   - Disabling a `Copy` deployment moves the files into a managed `vault/` directory instead of deleting or renaming with `.disabled` suffixes.
4. **Atomic Persistence**: All JSON writes (`config.json`, `sources.json`, `deployments.json`, `.asm-project.json`, `.asm-sources.json`) go through `paths::atomic_write` (write to a sibling temp file + `sync_all` + `rename`).
5. **Decoupled Agent Registry**: Agent directories and packaging strategies (`directory` vs `file`) live in `config.json`, with `universal-agent` (`~/.agents/skills` / `.agents/skills`) enabled by default and other agents (`claude-code`, `cursor`, `gemini-cli`, `custom-agent`) pre-configured as opt-in.

---

## 2. High-Level Architecture

```mermaid
flowchart TD
    Entry["src/main.rs (Cli::parse + logger::init)"] --> Dispatch["src/cli/mod.rs (dispatch)"]
    Dispatch -->|No subcommand| TUI["src/tui/ (Ratatui + Crossterm)"]
    Dispatch -->|Subcommand| CLI["src/cli/ (source.rs, manage.rs)"]

    subgraph TUI_Layer ["TUI Layer (src/tui/)"]
        EventLoop["mod.rs (Event Loop + Mouse Capture)"]
        AppState["app.rs (App + Async Sync + Action Dispatch)"]
        Action["action.rs (Action Enum + LayoutRegions)"]
        Views["components/ (Header, Sources, Skills, Preview, Footer)"]
        Modals["modals/ (Deploy, AddSource, Settings, Profiles, Adopt, Diff, Confirm, Conflict, DirBrowser)"]
    end

    subgraph Domain ["Domain & Engine Layer"]
        Config["src/config/ (schema, defaults, store)"]
        Core["src/core/ (skill, scanner, source, catalog, detector)"]
        Deploy["src/deploy/ (engine, fs_ops, manifest, formatter)"]
        Paths["src/paths.rs (AppPaths, XDG/Windows, atomic_write)"]
    end

    TUI --> EventLoop --> AppState
    AppState <--> Action
    AppState --> Views
    AppState --> Modals
    AppState --> Domain
    CLI --> Domain
```

---

## 3. Module & File Map

| Path | Responsibility |
| :--- | :--- |
| `src/main.rs` | Parses CLI flags (`clap`), initializes `AppPaths` and optional `logger`, dispatches to CLI or TUI. |
| `src/lib.rs` | Exposes crate modules for integration tests. |
| `src/paths.rs` | Cross-platform XDG/Windows path resolution, `~` expansion/shortening, and `atomic_write`. |
| `src/logger.rs` | Lightweight file logger (`~/.cache/asm/asm.log`) activated by `--verbose` or `ASM_LOG=1`. |
| `src/config/schema.rs` | Data models: `Config`, `Settings`, `AgentConfig`, `SkillProfile`, `DeploymentMode`, `PackagingMode`, `Scope`. |
| `src/config/defaults.rs` | Generates default `config.json` (`universal-agent` enabled by default; other adapters disabled by default). |
| `src/config/store.rs` | `load_or_init`, `save`, and `resolve_sources_cache_dir`. |
| `src/core/skill.rs` | `SKILL.md` YAML frontmatter parser with `# Header` + paragraph fallback, `scaffold_skill`, and `lint_skill`. |
| `src/core/scanner.rs` | Recursive `SKILL.md` discovery skipping `.git`, `node_modules`, `target`, `dist`, `.venv`, `venv`, `vendor`, `.asm`, and `.skillignore` patterns. |
| `src/core/source.rs` | `SourceRegistry` managing Global (`sources.json`) and Project (`.asm-sources.json`) sources (`LocalDir`, `LocalGit`, `RemoteGit`) + `git clone`/`fetch`/`pull --ff-only`. |
| `src/core/catalog.rs` | In-memory catalog, automatic `<source>/<skill>` disambiguation on name collisions, `SkimMatcherV2` fuzzy search, and `StatusFilter`. |
| `src/core/detector.rs` | Agent presence detection, on-disk agent directory scanning, broken symlink detection, and project stack tag inference (`detect_project_tags`). |
| `src/deploy/fs_ops.rs` | Cross-platform symlink/junction/copy primitives, safe symlink-aware removal, `move_entry` (with cross-device fallback), backups, and FNV-1a `compute_fingerprint`. |
| `src/deploy/formatter.rs` | Target-specific formatting in Copy mode (e.g. injecting Cursor `.mdc` frontmatter `description` + `alwaysApply: false`). |
| `src/deploy/manifest.rs` | `DeploymentStore` managing `deployments.json` and `.asm-project.json`, plus `vault_entry_path`. |
| `src/deploy/engine.rs` | Orchestrates `deploy_skills`, `toggle_skill`, `remove_skill`, `migrate_skill`, `find_broken_links`, `heal_broken_links`, `find_drifted_copies`, `sync_drifted_copies`, and `adopt_unmanaged_skill`. |
| `src/cli/mod.rs` | `clap` command definitions (`source`, `install`, `remove`, `enable`, `disable`, `migrate`, `list`, `search`, `info`, `doctor`, `new`, `lint`, `diff`, `adopt`, `profile`). |
| `src/cli/source.rs` | Source management CLI handlers. |
| `src/cli/manage.rs` | Deployment, lifecycle, diagnostics, scaffolding, linting, drift, adoption, and profile CLI handlers (`--dry-run`, `--json`). |
| `src/tui/mod.rs` | Terminal raw-mode/alternate-screen/mouse-capture lifecycle, panic-safe restore hook, and 120ms tick event loop. |
| `src/tui/action.rs` | `Action` enum and `LayoutRegions` bounding boxes for mouse hit-testing. |
| `src/tui/app.rs` | Central `App` state, key/mouse handlers, `Action` dispatcher, modal state transitions, and background `mpsc` git sync. |
| `src/tui/theme.rs` | `ThemePalette` presets (`default`, `catppuccin`, `nord`, `light`). |
| `src/tui/markdown.rs` | Syntax-highlighted `SKILL.md` renderer for the Preview pane. |
| `src/tui/ui.rs` | Responsive layout builder (3-pane wide layout; stacked 2-pane layout below 95 columns). |
| `src/tui/components/` | `header.rs`, `sources_pane.rs`, `skills_table.rs`, `preview_pane.rs`, `footer.rs`. |
| `src/tui/modals/` | `state.rs` (modal state structs) and `render.rs` (all modal overlays). |

---

## 4. On-Disk Storage Layout

### Global (`$XDG_CONFIG_HOME/asm` or `~/.config/asm` on Unix; `%APPDATA%\asm` on Windows)
- `config.json`: User settings, agent definitions, and saved `profiles`.
- `sources.json`: Global registered skill sources.
- `sources/<alias>/`: Cached clones of remote Git sources.
- `deployments.json`: Global deployment manifest (`DeploymentRecord[]`).
- `vault/<agent>/<skill>/`: Staging area for disabled `Copy`-mode global deployments.
- `backups/<timestamp>_<agent>_<name>`: Backups of unmanaged files overwritten with `BackupAndOverwrite`.
- `adopted-skills/<skill>/`: Default local source created when adopting unmanaged skills (`asm adopt` / `[o]`).

### Project-Local (`<project_root>`)
- `.asm-sources.json`: Project-scoped skill sources (created only when project sources exist).
- `.asm-project.json`: Project-scoped deployment manifest (created only when project deployments exist).
- `.asm/vault/` and `.asm/backups/`: Project-scoped vault and backup directories.

### Diagnostics (`$XDG_CACHE_HOME/asm` or `~/.cache/asm` on Unix; `%LOCALAPPDATA%\asm` on Windows)
- `asm.log`: Diagnostic log written when `--verbose` or `ASM_LOG=1` is active.

---

## 5. Key Engine Workflows

### Deployment & Overwrite Protection
1. `preflight_conflicts` checks every planned `target_path` using `fs::symlink_metadata` (`path_occupied`) so even broken symlinks are detected.
2. If an existing entry is **not** tracked in `DeploymentStore` and **not** a symlink already pointing to the same source, it is flagged as an `UnmanagedConflict`.
3. Depending on `ConflictPolicy`:
   - `Ask` (TUI): Returns `DeployReport.conflicts` and opens the `ConflictModal` (`Backup & Overwrite`, `Skip Existing`, `Abort`).
   - `Abort` (default CLI): Fails before mutating any target path.
   - `BackupAndOverwrite`: Moves the existing file/dir into `backups/` before deploying.
   - `Skip`: Leaves the existing file untouched and continues with other targets.

### Copy Drift Detection (`source_hash`)
- Every deployment computes an FNV-1a 64-bit fingerprint (`compute_fingerprint`) of the source directory (excluding `.git`) and stores it in `DeploymentRecord.source_hash`.
- `find_drifted_copies` compares the current fingerprint of `source_dir` against `source_hash` for enabled `Copy`-mode records.
- `sync_drifted_copies` (`asm diff --sync` or `[v]` in TUI) re-deploys from `source_dir` and updates `source_hash`.

### Non-Blocking TUI Sync
- Pressing `s` in the TUI clones `AppPaths` and `SourceRegistry`, spawns a worker `std::thread` to run `sync_all`, and polls an `mpsc::Receiver` inside `App::tick()` while rendering an animated spinner in `header.rs`.

---

## 6. Testing & Verification

Integration tests live in `tests/`:
- `tests/test_config.rs`: Default `config.json` initialization (`universal-agent` enabled by default), custom agents, and path resolution.
- `tests/test_skill_and_catalog.rs`: Frontmatter/fallback parsing, `.skillignore` & excluded directories, disambiguation, and fuzzy search.
- `tests/test_sources.rs`: Local directory source lifecycle and real `git` bare-repo sync.
- `tests/test_deploy_and_safety.rs`: Symlink/Copy deploy, Vault toggle, scope independence, overwrite guards, broken symlink healing, scope migration, `.mdc` formatting, copy drift sync, and unmanaged skill adoption.
- `tests/test_tui_and_cli.rs`: Headless TUI rendering with `ratatui::backend::TestBackend` (wide + narrow breakpoints, modals, settings, profiles) and end-to-end CLI command execution.

### Maintainer Verification Commands
```bash
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

---

## 7. Common Extension Points

- **Adding a new default Agent**: Add an entry to `default_config()` in `src/config/defaults.rs` (keep `enabled: false` unless it should be an active default).
- **Adding a new TUI Modal**:
  1. Add state struct + `ActiveModal` variant in `src/tui/modals/state.rs`.
  2. Add `Action` variant (if triggered globally) in `src/tui/action.rs` and bind it in `App::handle_key`.
  3. Handle modal key events in `App::handle_modal_key` (`src/tui/app.rs`).
  4. Render the overlay in `src/tui/modals/render.rs`.
- **Adding a new CLI Subcommand**: Add the `Commands` variant + `Args` struct in `src/cli/mod.rs`, implement the handler in `src/cli/manage.rs` (or a new submodule), and add a test case in `tests/test_tui_and_cli.rs`.
