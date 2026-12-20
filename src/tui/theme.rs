use ratatui::style::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeKind {
    Dark,
    Light,
    Monochrome,
}

impl ThemeKind {
    pub fn next(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Monochrome,
            Self::Monochrome => Self::Dark,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
            Self::Monochrome => "mono",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub kind: ThemeKind,
    pub bg: Color,
    pub surface: Color,
    pub border: Color,
    pub text: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub selection: Color,
    pub success: Color,
    pub warning: Color,
    pub error: Color,
    pub experiment: Color,
}

impl Theme {
    pub fn from_kind(kind: ThemeKind) -> Self {
        match kind {
            ThemeKind::Dark => Self {
                kind,
                bg: Color::Rgb(0x10, 0x15, 0x1E),
                surface: Color::Rgb(0x1B, 0x24, 0x32),
                border: Color::Rgb(0x34, 0x42, 0x55),
                text: Color::Rgb(0xE2, 0xE8, 0xF0),
                text_muted: Color::Rgb(0x94, 0xA3, 0xB8),
                accent: Color::Rgb(0x5E, 0xEA, 0xD4),
                selection: Color::Rgb(0xA5, 0xB4, 0xFC),
                success: Color::Rgb(0x4A, 0xDE, 0x80),
                warning: Color::Rgb(0xFB, 0xBF, 0x24),
                error: Color::Rgb(0xF8, 0x71, 0x71),
                experiment: Color::Rgb(0xC4, 0xB5, 0xFD),
            },
            ThemeKind::Light => Self {
                kind,
                bg: Color::Rgb(0xF8, 0xFA, 0xFC),
                surface: Color::Rgb(0xFF, 0xFF, 0xFF),
                border: Color::Rgb(0xCB, 0xD5, 0xE1),
                text: Color::Rgb(0x0F, 0x17, 0x2A),
                text_muted: Color::Rgb(0x47, 0x55, 0x69),
                accent: Color::Rgb(0x0F, 0x76, 0x6E),
                selection: Color::Rgb(0x43, 0x38, 0xCA),
                success: Color::Rgb(0x15, 0x80, 0x3D),
                warning: Color::Rgb(0xB4, 0x53, 0x09),
                error: Color::Rgb(0xB9, 0x1C, 0x1C),
                experiment: Color::Rgb(0x6D, 0x28, 0xD9),
            },
            ThemeKind::Monochrome => Self {
                kind,
                bg: Color::Reset,
                surface: Color::Reset,
                border: Color::Reset,
                text: Color::Reset,
                text_muted: Color::Reset,
                accent: Color::Reset,
                selection: Color::Reset,
                success: Color::Reset,
                warning: Color::Reset,
                error: Color::Reset,
                experiment: Color::Reset,
            },
        }
    }
}
