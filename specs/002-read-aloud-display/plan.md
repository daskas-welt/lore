# Implementation Plan: Read-Aloud Display

**Branch**: `002-read-aloud-display` | **Date**: 2026-11-30 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/002-read-aloud-display/spec.md`

## Summary

Lore is a TUI-only read-aloud display tool for dungeon masters. The DM browses content (areas, NPCs, groups, objects) in a fast terminal interface, filters by type, searches by name or tag, and reads the selected entry in a styled pane. The DM can also edit an entry body in place and save it back to the source file. The application is written in Rust with Ratatui and Crossterm. It is a native, offline, single-binary application.

The original Python/Textual implementation was replaced by this Rust port in November 2026. The user-visible behavior in `spec.md` is unchanged; this plan records the Rust architecture and the migration work.

## Technical Context

**Language/Version**: Rust 1.88+ (edition 2024)

**Primary Dependencies**:
- `ratatui` 0.30 — terminal layout, widgets, and rendering
- `crossterm` (re-exported by ratatui) — terminal input, mouse capture, raw mode
- `pulldown-cmark` — Markdown parsing for the content pane
- `serde`, `serde_json`, `serde_yaml` — frontmatter, YAML, and JSON parsing
- `regex` — read-aloud/DM section detection
- `dirs` — home directory discovery
- `unicode-width` — display-width calculations for wrapping
- `thiserror` — typed loader errors

**Dev Dependencies**:
- `cargo test` — unit and integration tests
- `tempfile` — filesystem fixtures
- Ratatui `TestBackend` — headless TUI rendering tests

**Storage**: Local files in `~/.lore/content/{areas,npcs,groups,objects}/`; theme preference in `~/.lore/config.json`

**Testing**: `cargo test` (unit tests in modules, integration tests in `tests/tui.rs`)

**Target Platform**: Cross-platform terminal (Windows, macOS, Linux)

**Project Type**: Native TUI desktop application

**Performance Goals**: Entry selection < 1s, search filter < 500ms

**Constraints**: Offline-only, single-user, no network dependencies

**Scale/Scope**: Up to 1000 entries, 4 content types

## Constitution Check

*Lore Constitution principles:*
1. **Speed** — Fast retrieval at the table. No friction.
2. **Simplicity** — Flat content structure. No campaigns, no nested hierarchies.
3. **Read-aloud ready** — Content formatted for immersive reading, not editing.
4. **Offline-first** — All data is local files. No network required.

All principles satisfied. The Rust port removes the Python runtime and ships as one native binary, which strengthens the speed and offline-first principles.

## Project Structure

### Documentation (this feature)

```text
specs/002-read-aloud-display/
├── spec.md              # Feature specification
├── plan.md              # This file
├── tasks.md             # Task list
└── checklists/
    └── requirements.md  # Specification quality checklist
```

### Source Code (repository root)

```text
src/
├── main.rs              # CLI argument parsing and entry point
├── lib.rs               # Terminal setup and event loop
├── app.rs               # Application state, filtering, search, input handling
├── config.rs            # Paths and persisted theme
├── content.rs           # Read-Aloud/DM section splitting
├── loader.rs            # Markdown/YAML/JSON parsing and entry loading
├── markdown.rs          # Markdown-to-ratatui renderer
├── model.rs             # EntryType and LoreEntry
├── theme.rs             # Light/dark palettes
└── ui.rs                # Ratatui layout and widgets

tests/
├── tui.rs               # Headless TestBackend integration tests
└── fixtures/content/    # Sample areas, NPCs, groups, objects

.github/workflows/
└── release.yml          # Cargo build + release on tag push

Cargo.toml
```

**Structure Decision**: Single binary crate with a library target. The library exposes the state machine and renderer so integration tests can drive them without a real terminal. Core modules (model, config, loader, content, markdown) are independently testable.

## Implementation Phases

### Phase 1: Core Foundation (TDD)

| Step | What | Tests |
|------|------|-------|
| 1.1 | `EntryType`/`LoreEntry` with validation | `model.rs` unit tests |
| 1.2 | `Config` paths and theme persistence | `config.rs` unit tests |
| 1.3 | Markdown/YAML/JSON parsing | `loader.rs` unit tests |
| 1.4 | `load_all_entries`, `load_entries_by_type`, `find_entry_by_name` | `loader.rs` unit tests |
| 1.5 | Read-Aloud/DM section splitting | `content.rs` unit tests |

**Exit criteria**: `cargo test` passes for model, config, loader, and content.

### Phase 2: Display Layer (TDD)

| Step | What | Tests |
|------|------|-------|
| 2.1 | Markdown renderer with headings/emphasis/lists/code | `markdown.rs` unit tests |
| 2.2 | Light/dark palette tokens | `theme.rs` unit tests |
| 2.3 | Word-wrap height helpers for scroll sizing | `ui.rs` unit tests |

**Exit criteria**: Styled lines render with correct text after stripping markup.

### Phase 3: TUI — Browse and Select (MVP)

| Step | What | Tests |
|------|------|-------|
| 3.1 | Header, clickable tabs, sidebar, content pane, footer | `tests/tui.rs` |
| 3.2 | Entry list with icons and selection | `tests/tui.rs` |
| 3.3 | Read-Aloud callout and DM-reference sections in the scrollable content pane | `tests/tui.rs` |
| 3.4 | Variants section | `tests/tui.rs` |
| 3.5 | Mouse click entry selection and tab filtering | `tests/tui.rs` |
| 3.6 | Inline editor with save/cancel and source-file persistence | `editor.rs`, `tests/tui.rs` |

**Exit criteria**: TUI renders entries, read-aloud text, responds to mouse clicks, and saves edits.

### Phase 4: Search (TDD)

| Step | What | Tests |
|------|------|-------|
| 4.1 | Search input and `/` focus | `app.rs` unit tests |
| 4.2 | Real-time filter by name and tag across all types | `app.rs`, `tests/tui.rs` |
| 4.3 | Empty results state | `tests/tui.rs` |
| 4.4 | Exact-match ranking | `app.rs` unit tests |

**Exit criteria**: Search filters instantly and restores the full list when cleared.

### Phase 5: Polish & Edge Cases

| Step | What | Tests |
|------|------|-------|
| 5.1 | Empty content directory message | `tests/tui.rs` |
| 5.2 | Invalid frontmatter warnings (skip, don't crash) | `loader.rs`, `tests/tui.rs` |
| 5.3 | Duplicate-name priority in `find_entry_by_name` | `loader.rs` unit tests |
| 5.4 | Special characters treated literally | `app.rs` unit tests |
| 5.5 | Help overlay, theme toggle, reload | `tests/tui.rs` |

### Phase 6: Distribution

| Step | What |
|------|------|
| 6.1 | Release profile (LTO, strip, single codegen unit) |
| 6.2 | GitHub Actions Cargo build for Windows and Linux |
| 6.3 | GitHub Releases with binary uploads |
| 6.4 | README and CHANGELOG updated for the Rust binary |

**Exit criteria**: `cargo build --release` produces a working binary; GitHub Actions builds and uploads on tag push.

## Build Order

```
Phase 1 (Core) → Phase 2 (Display) → Phase 3 (TUI) → Phase 4 (Search) → Phase 5 (Polish) → Phase 6 (Distribution)
```

Each phase is independently testable. The TUI is the first user-facing deliverable.

## Risk Areas

| Risk | Mitigation |
|------|-----------|
| Markdown presentation differences from Rich/Textual | Dedicated renderer tests for headings, emphasis, lists, code, quotes, rules |
| Mouse hit-testing drift after resize | Layout rectangles are recorded during each draw and used for hit-testing |
| Frontmatter parsing edge cases | Fixtures for YAML, JSON, missing frontmatter, unclosed frontmatter, invalid types |
| Cross-platform paths | `PathBuf` throughout; `dirs` for the home directory |
