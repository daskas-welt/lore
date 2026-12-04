//! Light/dark palette and persisted theme preference.
//!
//! All widget colors go through this module. The dark theme is the Monospace
//! Design TUI `Default` palette; the light theme uses the matching §R3.2 light
//! role values. The `accent` role is Lore's documented sixth role, used for the
//! read-aloud callout and key hints.

use ratatui::style::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    Light,
    #[default]
    Dark,
}

impl ThemeMode {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "light" => Some(ThemeMode::Light),
            "dark" => Some(ThemeMode::Dark),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::Light,
        }
    }
}

/// Named palettes from the Monospace Design TUI standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PaletteName {
    #[default]
    Default,
    Monochrome,
    Os2,
    Turbo,
    Amber,
    Green,
    Airlock,
}

impl PaletteName {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "default" => Some(Self::Default),
            "monochrome" | "mono" => Some(Self::Monochrome),
            "os2" | "os/2" => Some(Self::Os2),
            "turbo" | "turbo-pascal" => Some(Self::Turbo),
            "amber" => Some(Self::Amber),
            "green" => Some(Self::Green),
            "airlock" => Some(Self::Airlock),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Monochrome => "monochrome",
            Self::Os2 => "os2",
            Self::Turbo => "turbo",
            Self::Amber => "amber",
            Self::Green => "green",
            Self::Airlock => "airlock",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Monochrome => "Monochrome",
            Self::Os2 => "OS/2",
            Self::Turbo => "Turbo Pascal",
            Self::Amber => "Amber",
            Self::Green => "Green",
            Self::Airlock => "Airlock",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Default => Self::Monochrome,
            Self::Monochrome => Self::Os2,
            Self::Os2 => Self::Turbo,
            Self::Turbo => Self::Amber,
            Self::Amber => Self::Green,
            Self::Green => Self::Airlock,
            Self::Airlock => Self::Default,
        }
    }
}

/// Semantic foreground/background tokens used by the TUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub background: Color,
    pub foreground: Color,
    pub muted: Color,
    pub border: Color,
    pub primary: Color,
    pub primary_foreground: Color,
    pub accent: Color,
    /// Kept as an alias for `accent` while call sites migrate.
    pub gold: Color,
    pub selection: Color,
    pub error: Color,
    pub warning: Color,
    pub success: Color,
}

/// Whether the terminal can render colors. `NO_COLOR`, `CLICOLOR=0`, and
/// `TERM=dumb` all force attribute-only rendering.
pub fn color_enabled() -> bool {
    color_enabled_from(
        std::env::var("NO_COLOR").ok().as_deref(),
        std::env::var("CLICOLOR").ok().as_deref(),
        std::env::var("TERM").ok().as_deref(),
    )
}

fn color_enabled_from(no_color: Option<&str>, clicolor: Option<&str>, term: Option<&str>) -> bool {
    if no_color.is_some_and(|value| !value.is_empty()) {
        return false;
    }
    if clicolor.is_some_and(|value| value == "0") {
        return false;
    }
    if term.is_some_and(|value| value.eq_ignore_ascii_case("dumb")) {
        return false;
    }
    true
}

/// Whether animated feedback is allowed. `NO_MOTION`, `REDUCE_MOTION`, and
/// `TERM=dumb` all disable it.
pub fn motion_enabled() -> bool {
    motion_enabled_from(
        std::env::var("NO_MOTION").ok().as_deref(),
        std::env::var("REDUCE_MOTION").ok().as_deref(),
        std::env::var("TERM").ok().as_deref(),
    )
}

fn motion_enabled_from(
    no_motion: Option<&str>,
    reduce_motion: Option<&str>,
    term: Option<&str>,
) -> bool {
    if no_motion.is_some_and(|value| !value.is_empty()) {
        return false;
    }
    if reduce_motion.is_some_and(|value| !value.is_empty()) {
        return false;
    }
    if term.is_some_and(|value| value.eq_ignore_ascii_case("dumb")) {
        return false;
    }
    true
}

impl Palette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self {
                background: idx(255),
                foreground: idx(235),
                muted: idx(244),
                border: idx(250),
                primary: idx(189),
                primary_foreground: idx(25),
                accent: idx(172),
                gold: idx(172),
                selection: idx(254),
                error: idx(124),
                warning: idx(172),
                success: idx(28),
            },
            ThemeMode::Dark => Self {
                background: idx(235),
                foreground: idx(252),
                muted: idx(240),
                border: idx(240),
                primary: idx(17),
                primary_foreground: idx(231),
                accent: idx(220),
                gold: idx(220),
                selection: idx(236),
                error: idx(196),
                warning: idx(220),
                success: idx(40),
            },
        }
    }

    pub fn for_name(name: PaletteName, mode: ThemeMode) -> Self {
        match name {
            PaletteName::Default => Self::for_mode(mode),
            PaletteName::Monochrome => Self::monochrome(),
            PaletteName::Os2 => Self {
                background: idx(1),
                foreground: idx(14),
                muted: idx(7),
                border: idx(7),
                primary: idx(7),
                primary_foreground: idx(0),
                accent: idx(14),
                gold: idx(14),
                selection: idx(7),
                error: idx(12),
                warning: idx(14),
                success: idx(10),
            },
            PaletteName::Turbo => Self {
                background: idx(1),
                foreground: idx(15),
                muted: idx(7),
                border: idx(7),
                primary: idx(7),
                primary_foreground: idx(0),
                accent: idx(15),
                gold: idx(14),
                selection: idx(7),
                error: idx(12),
                warning: idx(14),
                success: idx(10),
            },
            PaletteName::Amber => Self {
                background: idx(0),
                foreground: idx(214),
                muted: idx(136),
                border: idx(136),
                primary: idx(214),
                primary_foreground: idx(0),
                accent: idx(214),
                gold: idx(214),
                selection: idx(0),
                error: idx(214),
                warning: idx(214),
                success: idx(214),
            },
            PaletteName::Green => Self {
                background: idx(0),
                foreground: idx(82),
                muted: idx(28),
                border: idx(28),
                primary: idx(82),
                primary_foreground: idx(0),
                accent: idx(82),
                gold: idx(82),
                selection: idx(0),
                error: idx(82),
                warning: idx(82),
                success: idx(82),
            },
            PaletteName::Airlock => Self {
                background: idx(235),
                foreground: idx(252),
                muted: idx(245),
                border: idx(245),
                primary: idx(236),
                primary_foreground: idx(231),
                accent: idx(214),
                gold: idx(214),
                selection: idx(236),
                error: idx(167),
                warning: idx(214),
                success: idx(117),
            },
        }
    }

    /// Attribute-only palette for Monochrome / NO_COLOR terminals.
    pub fn monochrome() -> Self {
        Self {
            background: Color::Reset,
            foreground: Color::White,
            muted: Color::White,
            border: Color::White,
            primary: Color::White,
            primary_foreground: Color::Black,
            accent: Color::White,
            gold: Color::White,
            selection: Color::Reset,
            error: Color::White,
            warning: Color::White,
            success: Color::White,
        }
    }
}

const fn idx(value: u8) -> Color {
    Color::Indexed(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_mode_round_trips() {
        assert_eq!(ThemeMode::parse("LIGHT"), Some(ThemeMode::Light));
        assert_eq!(ThemeMode::parse("dark"), Some(ThemeMode::Dark));
        assert_eq!(ThemeMode::parse("sepia"), None);
        assert_eq!(ThemeMode::Light.as_str(), "light");
    }

    #[test]
    fn toggle_swaps_modes() {
        assert_eq!(ThemeMode::Light.toggle(), ThemeMode::Dark);
        assert_eq!(ThemeMode::Dark.toggle(), ThemeMode::Light);
    }

    #[test]
    fn dark_is_the_default() {
        assert_eq!(ThemeMode::default(), ThemeMode::Dark);
    }

    #[test]
    fn dark_palette_uses_mono_default_roles() {
        let dark = Palette::for_mode(ThemeMode::Dark);
        assert_eq!(dark.background, Color::Indexed(235));
        assert_eq!(dark.foreground, Color::Indexed(252));
        assert_eq!(dark.accent, Color::Indexed(220));
        assert_eq!(dark.error, Color::Indexed(196));
        assert_eq!(dark.warning, Color::Indexed(220));
        assert_eq!(dark.success, Color::Indexed(40));
    }

    #[test]
    fn palette_names_parse_and_cycle() {
        assert_eq!(PaletteName::parse("OS/2"), Some(PaletteName::Os2));
        assert_eq!(PaletteName::parse("turbo-pascal"), Some(PaletteName::Turbo));
        assert_eq!(PaletteName::parse("sepia"), None);
        assert_eq!(PaletteName::default(), PaletteName::Default);
        assert_eq!(PaletteName::Default.next(), PaletteName::Monochrome);
        assert_eq!(PaletteName::Airlock.next(), PaletteName::Default);
    }

    #[test]
    fn named_palettes_resolve() {
        assert_eq!(
            Palette::for_name(PaletteName::Amber, ThemeMode::Dark).background,
            Color::Indexed(0)
        );
        assert_eq!(
            Palette::for_name(PaletteName::Airlock, ThemeMode::Dark).accent,
            Color::Indexed(214)
        );
    }

    #[test]
    fn color_detection_honors_environment_flags() {
        assert!(!color_enabled_from(Some("1"), None, None));
        assert!(!color_enabled_from(None, Some("0"), None));
        assert!(!color_enabled_from(None, None, Some("dumb")));
        assert!(color_enabled_from(None, None, Some("xterm-256color")));
        assert!(color_enabled_from(Some(""), None, None));
    }

    #[test]
    fn motion_detection_honors_reduced_motion_flags() {
        assert!(!motion_enabled_from(Some("1"), None, None));
        assert!(!motion_enabled_from(None, Some("1"), None));
        assert!(!motion_enabled_from(None, None, Some("dumb")));
        assert!(motion_enabled_from(None, None, Some("xterm-256color")));
    }

    #[test]
    fn monochrome_palette_uses_no_indexed_colors() {
        let mono = Palette::monochrome();
        for color in [
            mono.background,
            mono.foreground,
            mono.muted,
            mono.border,
            mono.primary,
            mono.primary_foreground,
            mono.accent,
            mono.gold,
            mono.selection,
            mono.error,
            mono.warning,
            mono.success,
        ] {
            assert!(!matches!(color, Color::Indexed(_)));
        }
    }

    #[test]
    fn palettes_differ_between_modes() {
        let light = Palette::for_mode(ThemeMode::Light);
        let dark = Palette::for_mode(ThemeMode::Dark);
        assert_ne!(light.background, dark.background);
        assert_ne!(light.foreground, dark.foreground);
        assert_ne!(light.accent, dark.accent);
    }
}
