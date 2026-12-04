# TUI-DESIGN.md — Lore

Project-specific source of truth for the Monospace Design TUI standard.
Lore adopts Mono around its existing Ratatui design: the layout and features
stay, while palette, keyboard, focus, footer, responsive behavior, and
terminal handling are brought into conformance.

---

## Meta

| Key              | Value                                         |
|------------------|-----------------------------------------------|
| Project          | Lore                                          |
| Standard URL     | https://coreyt.github.io/monospace-design-tui/ |
| Standard version | 0.3.0                                         |
| Palette          | Default                                       |
| Archetypes       | §11.3 File Manager (browse shell), §11.4 Editor (edit mode) |
| Workflow         | CRUD (List → Detail → Edit); Search → Act for `/` |
| Framework        | Ratatui 0.30.2 / Rust 2024                    |
| Minimum terminal | 40×24 compact; 80×24 standard                 |
| Target terminal  | 120×40                                        |
| Created          | 2026-12-05                                    |
| Last reviewed    | 2026-12-05                                    |

---

## Overrides

### [OVERRIDE] §11.3 Dual-pane split and file-operation keys

- **Rule:** §11.3
- **Original:** File Manager uses two 50/50 panes and binds F3 View, F4 Edit, F5 Copy, F6 Move, F7 Mkdir, F8 Delete.
- **Replacement:** Lore uses a fixed 38/62 split (list/detail) and restores the standard Tier 1 bindings: F3 Back/Cancel, F5 Refresh, F7/F8 scroll. There are no file operations; Lore is a description browser, not a file manager.
- **Action:** OVERRIDE
- **Scope:** Browse screen
- **Rationale:** The dual-pane structure fits Lore, but file-management commands would be misleading.
- **Decided:** 2026-12-05

### [OVERRIDE] §5.1 Semantic color roles — read-aloud accent

- **Rule:** §5.1
- **Original:** Applications define exactly five semantic roles: primary, secondary, tertiary, error, neutral.
- **Replacement:** Add a sixth **accent** role, mapped to Default warning (index 220 dark / 172 light), used only for the read-aloud callout and key hints. In Monochrome the callout uses bold + underline instead of color.
- **Action:** OVERRIDE
- **Scope:** All screens
- **Rationale:** The gold read-aloud callout is Lore's core visual identity. A named palette still supplies the value.
- **Decided:** 2026-12-05

### [WAIVE] §2.2 Next search result (`n`)

- **Rule:** §2.2
- **Original:** `n` advances to the next search result after `/`.
- **Action:** WAIVE
- **Scope:** Browse screen
- **Rationale:** Search is a live filter, not a result cursor. The filtered list is the result set; Up/Down move through it.
- **Decided:** 2026-12-05

### [WAIVE] §2.2 Menu bar activation (`F10` / `Alt`)

- **Rule:** §2.2
- **Original:** F10 / Alt activate the menu bar.
- **Action:** WAIVE
- **Scope:** All screens
- **Rationale:** Lore has no menu bar. All actions are direct keys shown in the footer.
- **Decided:** 2026-12-05

### [WAIVE] §2.2 Toggle/select (`Space`)

- **Rule:** §2.2
- **Original:** Space toggles checkboxes, radio buttons, or selection.
- **Action:** WAIVE
- **Scope:** Browse and edit screens
- **Rationale:** Lore has no toggles or multi-select. Enter activates the selection; Space is literal text in the editor.
- **Decided:** 2026-12-05

### [OVERRIDE] §2.2 Text-entry clipboard

- **Rule:** §2.2
- **Original:** Ctrl+X/Ctrl+C/Ctrl+V/Ctrl+Z cut, copy, paste, and undo in text inputs.
- **Replacement:** Ctrl+X and Ctrl+C write the selection to the terminal clipboard via OSC 52 and to an internal buffer; Ctrl+V pastes the internal buffer; Ctrl+Z undoes editor changes. Ctrl+Ins is an alias for copy. If the terminal rejects OSC 52, the edit still succeeds in the internal buffer and a status message says the system clipboard was unavailable.
- **Action:** OVERRIDE
- **Scope:** Search and inline editor
- **Rationale:** Avoids a platform clipboard dependency while keeping the standard key meanings and a working fallback.
- **Decided:** 2026-12-05

### [WAIVE] §9.1 Dual-rendering architecture

- **Rule:** §9.1
- **Original:** Applications SHOULD provide a separate linear semantic renderer for screen readers.
- **Action:** WAIVE
- **Scope:** All screens
- **Rationale:** Out of scope for this release; the TUI remains the only presentation layer. Track as a future enhancement.
- **Decided:** 2026-12-05

---

## Project Conventions

### [P1] Fixed pane geometry

The sidebar, detail pane, tab bar, and footer MUST keep the same positions for the life of a session and across launches. Focus moves; geometry does not. There is no rearrange mode and no persisted layout. Only the theme and palette are stored in `~/.lore/config.json`.

- **Level:** MUST
- **Applies to:** All screens
- **Decided:** 2026-12-05

### [P2] Responsive breakpoints

| Width | Layout | Footer | Tabs |
|-------|--------|--------|------|
| 40–79 Compact | List fills the main area; detail opens as an overlay with Enter, closes with Esc | 1 row, priority keys | `‹ Areas ›` with `[` / `]` and `n/5` |
| 80–119 Standard | Fixed 38/62 split | 1 row | Short labels |
| 120–159 Expanded | Fixed 38/62 split | 2 rows | Full labels |
| 160+ Wide | Fixed 38/62 split, sidebar capped at 52 cols | 2 rows | Full labels |

Sidebar width is `clamp(28, 38%, 52)`. Compact detail is an overlay, never a reflow: the list does not move, and closing the overlay restores identical geometry. Below 20 rows the header drops version text and help becomes scrollable.

- **Level:** MUST
- **Applies to:** All screens
- **Decided:** 2026-12-05

### [P3] No clipping

No rendered line may exceed its region. Overflow truncates with `…` or scrolls; it never wraps into a neighbouring pane or breaks alignment. All five test sizes must render every row at exactly the terminal width.

- **Level:** MUST
- **Applies to:** All screens
- **Decided:** 2026-12-05

### [P4] Color-independent state

Every semantic state MUST pair color with a label, icon, or shape: `✓ Saved`, `! warning`, `✗ failed`, `● Unsaved`, `⠹ Loading…`, `▸` selection. Focus uses a `▸` title marker plus border weight; selection uses reverse video. NO_COLOR, CLICOLOR=0, TERM=dumb, or the Monochrome palette forces attribute-only rendering.

- **Level:** MUST
- **Applies to:** All screens
- **Decided:** 2026-12-05

### [P5] Background I/O only

File loading, reload, and save MUST run off the UI thread. The event loop only polls events, drains results, and advances the busy indicator. Reload keeps the current entries visible; stale results are discarded by generation ID. Save keeps the editor open with `Saving…` and reports failure with retry.

- **Level:** MUST
- **Applies to:** Startup, reload, save
- **Decided:** 2026-12-05

### [P6] Terminal restore invariant

The alternate screen, raw mode, cursor visibility, and mouse capture MUST be restored on normal exit, on returned errors, and on panic. This is implemented with a fallible init behind an RAII guard plus a panic hook. SIGKILL cannot be recovered; external SIGTERM is only restored if a signal handler is added.

- **Level:** MUST
- **Applies to:** Process lifecycle
- **Decided:** 2026-12-05

### [P7] Named palettes and theme resolution

All colors MUST come from semantic roles in `theme.rs`; widgets MUST NOT contain color literals. The Default palette is the startup default. `p` cycles the Mono named palettes, `t` toggles light/dark where defined, and both are persisted. `background: terminal` (and `--transparent`) leaves backgrounds as `Color::Reset` for transparent terminals; selection then relies on reverse video.

- **Level:** MUST
- **Applies to:** All widgets
- **Decided:** 2026-12-05

### [P8] Motion and busy feedback

No blinking or flashing. The spinner advances at 250 ms (4 fps) and stops when idle. `NO_MOTION=1`, `REDUCE_MOTION=1`, or `TERM=dumb` makes all transitions instant and freezes the spinner to a static `…`. Operations over 100 ms show immediate feedback; 2–10 s loads show a step count (loaded/total files); failures include explanatory text.

- **Level:** MUST
- **Applies to:** All transient states
- **Decided:** 2026-12-05

### [P9] Component geometry

The search input is a one-row entry field with one cell of padding. Help is a Level 4 modal: double-line border, 2-column/1-row padding, centered title, scrim, width 30–72, height 7–40. The compact detail overlay is an expanded pane, not a dialog: single-line border, no scrim.

- **Level:** MUST
- **Applies to:** Search, help, compact detail
- **Decided:** 2026-12-05

### [P10] Focus model

Exactly one surface holds focus: Tabs, List, Detail, Search, or Editor. Tab/Shift+Tab cycle Tabs → List → Detail and back; `/` enters Search; `e` enters Editor. Arrow keys stay within the focused control; j/k move the list only when it is focused. Selected and focused are distinct and both visible.

- **Level:** MUST
- **Applies to:** Browse and edit screens
- **Decided:** 2026-12-05

### [P11] Lore key set

- **Level:** MUST
- **Applies to:** Browse screen
- Bindings: `?`/F1 help, `Esc`/F3 back, `r`/F5 reload, PgUp/F7 and PgDn/F8 scroll, `q` quit when no text input is focused, `/` search, `e` edit, `j`/`k` list movement, `h`/`l` previous/next tab, `[`/`]` previous/next tab, `gg`/`G` top/bottom, Ctrl+D/Ctrl+U half-page, Tab/Shift+Tab focus, Ctrl+Q quit from any layer.
- `h` no longer opens help; `?` and F1 do. Single-letter keys are case-insensitive and suppressed while text input has focus.
- **Decided:** 2026-12-05

---

## Decision Log

### 2026-12-05 — Mono adoption around the existing design

**Participants:** Lore maintainers

**Decisions:**
- Adopt Mono without redesigning the tabs, panes, search, or editor.
- Workflow: CRUD primary, Search → Act secondary.
- Screen archetypes: File Manager shell with overrides; Editor for edit mode.
- Palette: Default, with an accent role for the read-aloud callout.
- Fixed pane geometry; responsive compact overlay instead of reflow.
- Background I/O with visible busy states and a non-blinking spinner.
- Terminal restore via RAII guard and panic hook.

**Context:**
Lore is a mature Ratatui app at 0.3.1. The dual-pane browser already matches the Master-Detail and Footer Command Bar patterns. The adoption focuses on conformance and robustness rather than a visual rewrite.

### 2026-12-05 — MCP validation

**Participants:** Lore maintainers

**Decisions:**
- Confirmed CRUD as the workflow; Search → Act is secondary.
- Confirmed File Manager as the closest screen archetype, with file-operation bindings waived.
- Confirmed Default palette and Monochrome degradation.
- Added text-entry clipboard via OSC 52 instead of a platform clipboard dependency.
- Added progress step counts for loads and `NO_MOTION` handling.

**Context:**
Validation performed against the Monospace Design TUI MCP server (mono-tui, 21 tools). Sampling-based consultation is unavailable in this client, so design data came from direct tool queries.
