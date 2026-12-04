# Changelog

All notable changes to Lore will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.4.0] - 2026-12-05

### Added
- Adopted the Monospace Design TUI standard: `TUI-DESIGN.md`, Default palette, semantic color roles, compact/standard/expanded layouts, footer key strips, and focus markers
- Responsive compact mode below 80 columns: full-width list with an `Enter` detail overlay
- Keyboard: `h`/`l` and `[`/`]` tab switching, `gg`/`G`, `Ctrl+D`/`Ctrl+U`, `Tab`/`Shift+Tab` focus, F3/F5/F7/F8 duals, `Ctrl+Q`, case-insensitive letters, and editor undo with `Ctrl+Z`
- Monochrome rendering for `NO_COLOR`, `CLICOLOR=0`, and `TERM=dumb`; `NO_MOTION`/`REDUCE_MOTION` freeze the busy spinner
- Background startup, reload, and save with a non-blocking spinner, per-file load progress, and stale-result protection
- Text-entry clipboard: `Ctrl+C` / `Ctrl+X` copy or cut the current line via OSC 52 plus an internal buffer; `Ctrl+V` pastes at the cursor
- Named palette cycling with `p` (Default, Monochrome, OS/2, Turbo Pascal, Amber, Green, Airlock) and persistence
- `--transparent` / `"background": "terminal"` leaves the terminal background unpainted
- Terminal session guard and panic hook that restore the alternate screen, raw mode, and mouse capture

### Changed
- Dark mode is now the default and uses the Default palette; `t` still toggles light/dark
- The search field is a one-row entry field; the footer is two rows at 120+ columns
- `h` no longer opens help; use `?` or F1
- `Ctrl+C` no longer quits in text inputs; use `q` from the list or `Ctrl+Q` anywhere

### Fixed
- Reload keeps the current content visible instead of blocking the event loop
- Save failures keep the editor open with an error message and retry path
- Standard-width footer no longer clips status or loading text
- The editor opens on the first body line instead of the blank separator after frontmatter
- OSC 52 clipboard writes are emitted by the interactive binary and suppressed from test output

## [0.3.1] - 2026-12-01

### Fixed
- Linux release archives now preserve the executable bit on `lore`, so `./lore` runs directly after extraction instead of failing with Permission denied
- Release workflow now smoke-tests each built binary and verifies the packaged Linux archive before publishing

## [0.3.0] - 2026-11-30

### Added
- Inline editing of entry bodies (`e` to edit, `Ctrl+S` to save, `Esc` to cancel); Markdown frontmatter is preserved and YAML/JSON documents update their `description` or `content` field
- Edit-mode cursor movement, multi-line insertion, deletion, and unsaved-change confirmation

### Changed
- Rewrote Lore in Rust with [Ratatui](https://ratatui.rs/) and Crossterm; the Python/Textual implementation is retired
- Type filters are clickable-only; the `1`-`5`, `Tab`, and `Shift+Tab` filter shortcuts were removed to match the specification
- Native single-binary distribution for Windows and Linux via Cargo
- Markdown rendering now uses `pulldown-cmark` with a dedicated Ratatui renderer (headings, emphasis, lists, code, quotes, rules, tables)
- Search now always spans every entry type, matching the specification, and ranks exact/prefix name matches first
- Read-Aloud and DM-reference sections are rendered as styled sections in the scrollable content pane
- Long Read-Aloud and DM-reference sections are fully reachable by scrolling instead of being clipped by fixed-height callouts
- Added a headless `TestBackend` integration suite for layout, search, mouse clicks, help, warnings, and theme persistence
- Release workflow now builds with Cargo instead of PyInstaller

### Fixed
- A present but non-string `type` value is now treated as invalid frontmatter and skipped with a warning instead of silently defaulting to `area`

### Removed
- Python runtime, Textual dependency, PyInstaller spec, and Python application tests

## [0.2.1] - 2026-09-09

### Fixed
- Bundle `rich` (and `rich.panel`/`rich.text`) in PyInstaller exe and install project deps in Release workflow — `v0.2.0` exe crashed with `ModuleNotFoundError: No module named 'rich'` (lore.spec, .github/workflows/release.yml)
- Bundle all `textual` lazy-loaded widgets (`_markdown_viewer`, `_tabs`, `_list_view`, etc.) — `v0.2.1` pre-release crashed with `No module named 'textual.widgets._markdown_viewer'` (lore.spec)
- Build exe as console app (`console=True` in lore.spec) — windowed build left `stdin` as `None`, crashing Textual's Win32 driver on `fileno()` when double-clicked

## [0.2.0] - 2026-09-09

### Added
- Emoji type icons in entry list and content header: ⛰️ area, 🧙 npc, ⚔️ group, 🗡️ object (src/lore/tui.py:30)
- Polished typography for right pane: gold italic **📖 Read-Aloud** callout plus DM-reference strip (Atmosphere / Hazards / Hooks / Sounds) parsed from inline `Key:` sections in entry content (src/lore/tui.py:split_sections)

### Fixed
- Move `dependencies` out of `[project.urls]` in pyproject.toml — built wheels previously declared zero runtime dependencies so `pip install lore` succeeded without `textual`/`rich` etc. (pyproject.toml)

## [0.1.0] - 2026-08-27

### Added
- Full-screen TUI built with Textual
- Tab navigation: All, Areas, NPCs, Groups, Objects
- Live search with `SuggestFromList` autocomplete
- Markdown rendering of entry content
- Command palette (`ctrl+backslash`)
- Light/dark theme toggle persisted to `~/.lore/config.json`
- `load_all_entries(entry_type=None)` with optional `fixtures_dir` parameter
- Content loader with YAML/JSON/Markdown frontmatter parsing
- 79 generic, reusable entries across all four types
- Integration tests for TUI workflow
- PyInstaller builds for Windows and Linux via `lore.spec`

[0.1.0]: https://github.com/daskas-welt/lore/releases/tag/v0.1.0
