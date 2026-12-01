//! Light/dark palette and persisted theme preference.

use ratatui::style::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    Light,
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

/// Foreground/background tokens used by the TUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub background: Color,
    pub foreground: Color,
    pub muted: Color,
    pub border: Color,
    pub primary: Color,
    pub primary_foreground: Color,
    pub accent: Color,
    pub gold: Color,
    pub selection: Color,
    pub error: Color,
    pub warning: Color,
    pub success: Color,
}

impl Palette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self {
                background: rgb(0xF7, 0xF6, 0xF2),
                foreground: rgb(0x16, 0x15, 0x0F),
                muted: rgb(0x73, 0x73, 0x73),
                border: rgb(0xD4, 0xD4, 0xD4),
                primary: rgb(0x16, 0x15, 0x0F),
                primary_foreground: rgb(0xF7, 0xF6, 0xF2),
                accent: rgb(0x9A, 0x34, 0x12),
                gold: rgb(0xA1, 0x62, 0x07),
                selection: rgb(0xE5, 0xE5, 0xE5),
                error: rgb(0xDC, 0x26, 0x26),
                warning: rgb(0xB4, 0x53, 0x09),
                success: rgb(0x15, 0x80, 0x3D),
            },
            ThemeMode::Dark => Self {
                background: rgb(0x0A, 0x0A, 0x0A),
                foreground: rgb(0xFA, 0xFA, 0xFA),
                muted: rgb(0xA3, 0xA3, 0xA3),
                border: rgb(0x40, 0x40, 0x40),
                primary: rgb(0xE5, 0xE5, 0xE5),
                primary_foreground: rgb(0x17, 0x17, 0x17),
                accent: rgb(0xFB, 0xBF, 0x24),
                gold: rgb(0xFB, 0xBF, 0x24),
                selection: rgb(0x26, 0x26, 0x26),
                error: rgb(0xFF, 0x64, 0x67),
                warning: rgb(0xFB, 0xBF, 0x24),
                success: rgb(0x4A, 0xDE, 0x80),
            },
        }
    }
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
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
    fn palettes_differ_between_modes() {
        let light = Palette::for_mode(ThemeMode::Light);
        let dark = Palette::for_mode(ThemeMode::Dark);
        assert_ne!(light.background, dark.background);
        assert_ne!(light.foreground, dark.foreground);
    }
}
