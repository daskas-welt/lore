# Tasks: Read-Aloud Display (Rust / Ratatui)

**Input**: Design documents from `/specs/002-read-aloud-display/`

**Prerequisites**: plan.md, spec.md

**Tests**: TDD — write tests alongside each module and run `cargo test` at every checkpoint.

**Organization**: Tasks are grouped by phase. Each phase produces an independently testable deliverable.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story (US1, US2)

---

## Phase 1: Project Setup

- [x] T001 Create `Cargo.toml` with Ratatui 0.30, Crossterm backend, serde, pulldown-cmark, regex, dirs, unicode-width, thiserror, and dev-dependencies
- [x] T002 Update `.gitignore` with Rust build output, editor, OS, and local config patterns

**Checkpoint**: `cargo metadata` resolves the project.

---

## Phase 2: Core Foundation

**Purpose**: Data models, config, content sections, parsing, and rendering — everything the TUI depends on.

### Tests + Implementation

- [x] T003 [P] Unit tests and implementation for `EntryType`/`LoreEntry` validation in `src/model.rs`
- [x] T004 [P] Unit tests and implementation for `Config` paths, content directories, and theme persistence in `src/config.rs`
- [x] T005 [P] Unit tests and implementation for Read-Aloud/Atmosphere/Hazards/Hooks/Sounds splitting in `src/content.rs`
- [x] T006 [P] Unit tests and implementation for Markdown/YAML/JSON parsing, `load_all_entries`, `load_entries_by_type`, and `find_entry_by_name` in `src/loader.rs`
- [x] T007 [P] Unit tests and implementation for the Markdown-to-ratatui renderer in `src/markdown.rs`
- [x] T008 [P] Unit tests and implementation for the light/dark palette in `src/theme.rs`
- [x] T009 [P] Unit tests for word-wrap height helpers in `src/ui.rs`

**Checkpoint**: `cargo test` passes for all core modules.

---

## Phase 3: User Story 1 — Browse and Select Entry from List (Priority: P1) — MVP

**Goal**: DM launches the TUI, sees entries in the sidebar, clicks one, reads the styled text, and uses clickable type filters.

**Independent Test**: Launch `lore`, see the entry list, click an entry, read the formatted text.

### Implementation

- [x] T010 [US1] Implement application state, filtering, selection, and input handling in `src/app.rs`
- [x] T011 [US1] Render header, tabs, sidebar, search box, content pane, and footer in `src/ui.rs`
- [x] T012 [US1] Render the Read-Aloud callout, DM-reference strip, tags, and variants in `src/ui.rs`
- [x] T013 [US1] Implement mouse click selection, clickable tabs, and mouse-wheel scrolling in `src/app.rs`
- [x] T014 [US1] Implement keyboard navigation, help overlay, theme toggle, and reload in `src/app.rs`
- [x] T015 [US1] Wire terminal setup, mouse capture, event loop, and restore in `src/lib.rs` and `src/main.rs`

**Checkpoint**: TUI launches, lists entries, shows read-aloud content, and supports mouse and keyboard selection.

---

## Phase 4: User Story 2 — Quick Search and Filter (Priority: P2)

**Goal**: DM types in the search bar and the entry list filters in real time across all types.

**Independent Test**: Type a query, verify the list filters instantly; clear search, verify the full list returns.

### Implementation

- [x] T016 [US2] Implement real-time search by name and tag across all entry types in `src/app.rs`
- [x] T017 [US2] Rank exact and prefix name matches ahead of substring and tag-only matches in `src/app.rs`
- [x] T018 [US2] Render the "no matches" list state and content-pane empty state in `src/ui.rs`
- [x] T019 [US2] Handle search focus, typing, backspace, Enter, and Escape in `src/app.rs`

**Checkpoint**: Search works across all types and clearing restores the list.

---

## Phase 5: Polish & Edge Cases

- [x] T020 [P] Empty content directory: show `~/.lore/content/` guidance in `src/ui.rs`
- [x] T021 [P] Invalid frontmatter: skip the file and collect a warning, never crash, in `src/loader.rs`
- [x] T022 [P] Duplicate names: exact match priority in `find_entry_by_name` in `src/loader.rs`
- [x] T023 [P] Special characters in search: literal substring matching, no regex, in `src/app.rs`
- [x] T024 [P] Warning count in the footer and skipped-file details in help in `src/ui.rs`
- [x] T025 Run the full test suite and verify all pass

---

## Phase 6: Distribution and Documentation

- [x] T026 Remove the Python application entrypoint, PyInstaller spec, Python tests, and `pyproject.toml`; keep developer PDF scripts
- [x] T027 Rewrite `README.md` for Rust installation, build, usage, navigation, and content format
- [x] T028 Update `CHANGELOG.md` with the 0.3.0 Rust/Ratatui release
- [x] T029 Update `.speckit.constitution` architecture to Rust + Ratatui
- [x] T030 Replace the Python release workflow with a Cargo build matrix for Windows and Linux in `.github/workflows/release.yml`
- [x] T031 Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`
- [x] T032 Run a headless smoke render via Ratatui `TestBackend` and verify the full layout

---

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1 (Setup)**: No dependencies
- **Phase 2 (Foundation)**: Depends on Phase 1
- **Phase 3 (TUI / US1)**: Depends on Phase 2
- **Phase 4 (Search / US2)**: Depends on Phase 3
- **Phase 5 (Polish)**: Depends on all user stories
- **Phase 6 (Distribution)**: Depends on Phase 5

### Parallel Opportunities

- T003–T009: Core modules are independent files
- T010–T014: App state and UI can be developed against fixed interfaces
- T020–T024: Edge cases touch separate modules
- T027–T030: Documentation and CI are independent

---

## Notes

- TDD enforced: write the test first, watch it fail, then implement
- Commit after each logical group
- Stop at any checkpoint to validate independently
- TUI supports inline editing and saving; no raw source view

---

## Phase 7: Convergence

- [x] T033 Implement inline editing and saving for entry content in the TUI, replacing the view-only behavior and persisting changes to the entry's source file, per spec Clarifications 2026-08-27 (read-write) (missing)
- [x] T034 Remove the `1`-`5`, `Tab`, and `Shift+Tab` type-filter shortcuts so type filters are clickable-only, and update the help overlay, footer, README, and tests, per spec Clarifications 2026-08-27 (clickable buttons only) (contradicts)

---

## Phase 8: Convergence

- [x] T035 Make long Read-Aloud and DM-reference callouts fully readable by allowing them to scroll or expand instead of clipping at fixed height caps, per FR-004/SC-003 (partial)
- [x] T036 Treat a present but non-string `type` value as invalid frontmatter, skip the file with a warning, and add a loader test, per FR-006 (partial)
