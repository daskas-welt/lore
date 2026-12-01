# Lore

A read-aloud companion for Dungeon Masters. Browse, search, and display ready-made descriptions of areas, NPCs, groups, and objects at the table.

[![Latest Version](https://img.shields.io/github/v/release/daskas-welt/lore)](https://github.com/daskas-welt/lore/releases)
[![Changelog](https://img.shields.io/badge/changelog-CHANGELOG.md-blue)](CHANGELOG.md)

![Lore TUI - NPC detail view with tags, description, and variants](docs/screenshot.png)

> **NPCs tab:** Left: searchable entry list; Right: selected entry with tags, markdown description, read-aloud callout, DM-reference strip, and variants. Top tabs filter by All / Areas / NPCs / Groups / Objects; the bottom bar shows `q Quit`, `/ Search`, `h Help`, and `t Theme`.

## About

Lore is a text-based tool for DMs who want instant access to read-aloud descriptions during sessions. It loads a flat library of markdown entries from `~/.lore/content/` and presents them in a filterable, searchable terminal interface.

**What it does:**
- Browse entries by type with clear markers (area, NPC, group, object)
- Search across all entries by name or tag in real time
- Styled read-aloud display: `Read-Aloud:` as a gold italic callout, `Atmosphere` / `Hazards` / `Hooks` / `Sounds` as a pinned DM-reference strip
- Full markdown rendering for the rest of the body
- Filter by category with clickable tabs or number keys
- Mouse and keyboard navigation
- Light and dark themes persisted to `~/.lore/config.json`

**What it is not:**
- Not a VTT or virtual tabletop
- Not a character sheet manager
- Not a dice roller
- Not a campaign tracker

Lore is designed for DMs who prefer pen-and-paper but want a fast way to pull up pre-written descriptions during play.

## Installation

Lore is a single native binary built with Rust and [Ratatui](https://ratatui.rs/). No Python or runtime dependencies are required.

### Build from source

Install a Rust toolchain (1.88 or newer) from [rustup.rs](https://rustup.rs/), then:

```bash
git clone https://github.com/daskas-welt/lore.git
cd lore
cargo build --release
```

The binary is `target/release/lore` (`target\release\lore.exe` on Windows). Copy it anywhere on your `PATH`.

### Pre-built binaries

Download the latest release for your platform from the [Releases](https://github.com/daskas-welt/lore/releases) page:

- **Windows** — `lore-windows.zip`, extract and run `lore.exe`
- **Linux** — `lore-linux.tar.gz`, extract and run `./lore`

Both are self-contained executables. Run from a terminal; double-clicking a windowed executable without a console will not work.

## Usage

```bash
lore
```

This launches the full-screen TUI.

By default Lore reads `~/.lore/content/`. To use a different library:

```bash
lore --content-dir ./my-campaign
```

### Navigation

| Key | Action |
|-----|--------|
| `1`–`5` | Switch tabs (All, Areas, NPCs, Groups, Objects) |
| `Tab` / `Shift+Tab` | Cycle type filters |
| `up` / `down` or `j` / `k` | Navigate entry list |
| `PgUp` / `PgDn` | Scroll the entry text |
| `/` | Focus search |
| `Enter` | Leave search |
| `Esc` | Clear search / close help |
| `t` | Toggle light/dark theme |
| `r` | Reload content from disk |
| `h` / `?` / `F1` | Help |
| `q` / `Ctrl+C` | Quit |

Mouse clicks select entries and switch tabs. The scroll wheel moves the list or the entry text, depending on where the pointer is.

### Search

Type in the search box to filter by name or tag. Search always covers every entry type, so a query still finds an NPC while the Areas tab is active. Exact name matches rank first, followed by prefix matches, substring matches, and tag matches. Clearing the search restores the current type list.

### Theme

Toggle light/dark mode with `t`. The choice is saved to `~/.lore/config.json`.

## Content Structure

Entries live in `~/.lore/content/`:

```text
~/.lore/content/
├── areas/
│   ├── forest.md
│   ├── cave.md
│   └── ...
├── npcs/
│   ├── fighter.md
│   ├── mage.md
│   └── ...
├── groups/
│   ├── thieves-guild.md
│   ├── orc-warband.md
│   └── ...
└── objects/
    ├── magic-sword.md
    ├── ancient-relic.md
    └── ...
```

## Content Format

Each entry is a markdown file with YAML frontmatter. Body text before the first `Key:` is rendered as markdown; structured keys are parsed into styled panels.

```markdown
---
name: "Narrow Defile"
type: area
tags: [mountain, ambush, narrow]
---

The pass narrows to a knife-cut between two shoulders of rock. Wind screams through the gap, carrying grit and the distant smell of smoke.

**Read-Aloud**: *The path ahead pinches to a single-file gap. Above it, the rock leans close enough to touch, and somewhere beyond the wind you hear the scrape of a boot on stone.*

**Atmosphere**: Howling wind, cold shadows, a sense of being watched.
**Hazards**: Falling rocks, poor footing, hidden archers.
**Hooks**: A caravan overdue, a signal fire, a body in the pass.
**Sounds**: Wind through stone, loose pebbles, a snapped branch.
```

### Frontmatter

| Key | Required | Description |
|-----|----------|-------------|
| `name` | No | Display name. Falls back to `title`, the first `# heading`, or the filename. |
| `type` | No | One of `area`, `npc`, `group`, `object`. Defaults to `area`. |
| `tags` | No | List of searchable tags. |
| `variants` | No | Named alternate readings, rendered under a **Variants** heading. |

YAML (`.yaml`, `.yml`) and JSON (`.json`) files with the same keys are also supported. Files with invalid frontmatter or an unknown type are skipped and reported as warnings.

### Structured sections

Inside the body, these keys become styled panels:

| Key | Placement |
|-----|-----------|
| `Read-Aloud` | Gold italic callout above the body |
| `Atmosphere` | DM-reference strip below the body |
| `Hazards` | DM-reference strip below the body |
| `Hooks` | DM-reference strip below the body |
| `Sounds` | DM-reference strip below the body |

Keys are case-insensitive and accept `Read Aloud` as well as `Read-Aloud`. A leading `# heading` that duplicates the entry name is hidden from the body.

## Development

```bash
cargo test          # unit + headless TUI integration tests
cargo fmt           # format
cargo clippy --all-targets -- -D warnings
cargo run           # launch from the repository
cargo run -- --content-dir tests/fixtures/content
```

The TUI renders against Ratatui's `TestBackend` in `tests/tui.rs`, so layout, search, mouse clicks, and theme behavior are covered without a real terminal.

The `scripts/` directory contains optional Python utilities for extracting read-aloud text from PDFs. They are not part of the Lore binary.

## License

See the repository for license information.
