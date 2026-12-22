//! Colour themes. Ember is the default; the others are a click away in the theme menu.

use gpui::{rgb, rgba, Global, Rgba};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeId {
    Ember,
    Midnight,
    Forest,
    Nebula,
    Daylight,
    Paper,
}

impl ThemeId {
    pub const ALL: [ThemeId; 6] = [
        ThemeId::Ember,
        ThemeId::Midnight,
        ThemeId::Forest,
        ThemeId::Nebula,
        ThemeId::Daylight,
        ThemeId::Paper,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ThemeId::Ember => "Ember",
            ThemeId::Midnight => "Midnight",
            ThemeId::Forest => "Forest",
            ThemeId::Nebula => "Nebula",
            ThemeId::Daylight => "Daylight",
            ThemeId::Paper => "Paper",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            ThemeId::Ember => "ember",
            ThemeId::Midnight => "midnight",
            ThemeId::Forest => "forest",
            ThemeId::Nebula => "nebula",
            ThemeId::Daylight => "daylight",
            ThemeId::Paper => "paper",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.key() == key)
    }
}

/// Every colour the UI uses. Views read it with `cx.global::<Theme>()`.
#[derive(Clone, Debug)]
pub struct Theme {
    pub id: ThemeId,
    pub dark: bool,
    /// Window background (behind the panels).
    pub bg: Rgba,
    /// Sidebar and bars.
    pub panel: Rgba,
    /// Editor surfaces.
    pub surface: Rgba,
    /// Inputs and raised controls.
    pub raised: Rgba,
    pub hover: Rgba,
    pub selected: Rgba,
    pub border: Rgba,
    pub border_strong: Rgba,
    pub text: Rgba,
    pub text_muted: Rgba,
    pub text_faint: Rgba,
    pub accent: Rgba,
    pub accent_hover: Rgba,
    pub accent_text: Rgba,
    pub accent_soft: Rgba,
    pub success: Rgba,
    pub warning: Rgba,
    pub danger: Rgba,
    pub info: Rgba,
    pub purple: Rgba,
    pub selection: Rgba,
    // Syntax colours for JSON and {{variables}}.
    pub syn_key: Rgba,
    pub syn_string: Rgba,
    pub syn_number: Rgba,
    pub syn_bool: Rgba,
    pub syn_punct: Rgba,
    pub syn_var: Rgba,
}

impl Global for Theme {}

impl Theme {
    pub fn get(id: ThemeId) -> Self {
        match id {
            ThemeId::Ember => Self::dark_base(
                id, 0x161618, 0x1c1c1f, 0x202024, 0x2a2a2f, 0xff7a1a, 0xff9442,
            ),
            ThemeId::Midnight => Self {
                bg: rgb(0x0d1117),
                panel: rgb(0x111722),
                surface: rgb(0x141b27),
                raised: rgb(0x1b2433),
                hover: rgb(0x1f2a3c),
                selected: rgb(0x22324b),
                border: rgb(0x223047),
                border_strong: rgb(0x2e4160),
                ..Self::dark_base(
                    id, 0x0d1117, 0x111722, 0x141b27, 0x1b2433, 0x4c9aff, 0x6eaeff,
                )
            },
            ThemeId::Forest => Self {
                bg: rgb(0x101512),
                panel: rgb(0x131a16),
                surface: rgb(0x17201b),
                raised: rgb(0x1e2a23),
                hover: rgb(0x22302a),
                selected: rgb(0x253a2f),
                border: rgb(0x24332b),
                border_strong: rgb(0x31463a),
                ..Self::dark_base(
                    id, 0x101512, 0x131a16, 0x17201b, 0x1e2a23, 0x3ccf8e, 0x5fe0a5,
                )
            },
            ThemeId::Nebula => Self {
                bg: rgb(0x14111c),
                panel: rgb(0x191524),
                surface: rgb(0x1d192b),
                raised: rgb(0x262138),
                hover: rgb(0x2b2540),
                selected: rgb(0x352c52),
                border: rgb(0x2c2642),
                border_strong: rgb(0x3d3459),
                ..Self::dark_base(
                    id, 0x14111c, 0x191524, 0x1d192b, 0x262138, 0xb07cff, 0xc59bff,
                )
            },
            ThemeId::Daylight => Self::light_base(id, 0xff6a00, 0xe85f00),
            ThemeId::Paper => Self {
                bg: rgb(0xf3efe6),
                panel: rgb(0xf7f3ea),
                surface: rgb(0xfffcf5),
                raised: rgb(0xffffff),
                hover: rgb(0xece6d8),
                selected: rgb(0xe6dcc6),
                border: rgb(0xe2dacb),
                border_strong: rgb(0xcfc4ad),
                text: rgb(0x2c2722),
                text_muted: rgb(0x6f665a),
                text_faint: rgb(0xa1978a),
                ..Self::light_base(id, 0x2f6f5e, 0x255a4c)
            },
        }
    }

    fn dark_base(
        id: ThemeId,
        bg: u32,
        panel: u32,
        surface: u32,
        raised: u32,
        accent: u32,
        accent_hover: u32,
    ) -> Self {
        let a = rgb(accent);
        Self {
            id,
            dark: true,
            bg: rgb(bg),
            panel: rgb(panel),
            surface: rgb(surface),
            raised: rgb(raised),
            hover: rgb(0x2e2e34),
            selected: rgb(0x34343b),
            border: rgb(0x2b2b31),
            border_strong: rgb(0x3a3a42),
            text: rgb(0xe8e8ea),
            text_muted: rgb(0xa0a0a8),
            text_faint: rgb(0x6c6c75),
            accent: a,
            accent_hover: rgb(accent_hover),
            accent_text: rgb(0x111111),
            accent_soft: Rgba { a: 0.16, ..a },
            success: rgb(0x3ccf8e),
            warning: rgb(0xf5b942),
            danger: rgb(0xff5c5c),
            info: rgb(0x58a6ff),
            purple: rgb(0xc08cff),
            selection: Rgba { a: 0.30, ..a },
            syn_key: rgb(0x8cc8ff),
            syn_string: rgb(0xa8dc8a),
            syn_number: rgb(0xf5b46b),
            syn_bool: rgb(0xd29cff),
            syn_punct: rgb(0x8a8a94),
            syn_var: a,
        }
    }

    fn light_base(id: ThemeId, accent: u32, accent_hover: u32) -> Self {
        let a = rgb(accent);
        Self {
            id,
            dark: false,
            bg: rgb(0xeef0f3),
            panel: rgb(0xf6f7f9),
            surface: rgb(0xffffff),
            raised: rgb(0xffffff),
            hover: rgb(0xe9ebef),
            selected: rgb(0xe2e6ec),
            border: rgb(0xdfe2e8),
            border_strong: rgb(0xc9ced7),
            text: rgb(0x1f2329),
            text_muted: rgb(0x5b6370),
            text_faint: rgb(0x9199a5),
            accent: a,
            accent_hover: rgb(accent_hover),
            accent_text: rgb(0xffffff),
            accent_soft: Rgba { a: 0.12, ..a },
            success: rgb(0x1a9c5f),
            warning: rgb(0xb7791f),
            danger: rgb(0xd93838),
            info: rgb(0x2b6fd6),
            purple: rgb(0x8250df),
            selection: Rgba { a: 0.22, ..a },
            syn_key: rgb(0x0b5cad),
            syn_string: rgb(0x2a7a2a),
            syn_number: rgb(0xb35900),
            syn_bool: rgb(0x8250df),
            syn_punct: rgb(0x7a828e),
            syn_var: a,
        }
    }

    /// Colour for an HTTP method badge.
    pub fn method_color(&self, method: &str) -> Rgba {
        match method {
            "GET" => self.success,
            "POST" => self.warning,
            "PUT" => self.info,
            "PATCH" => self.purple,
            "DELETE" => self.danger,
            _ => self.text_muted,
        }
    }

    pub fn status_color(&self, status: u16) -> Rgba {
        match status {
            200..=299 => self.success,
            300..=399 => self.info,
            400..=499 => self.warning,
            _ => self.danger,
        }
    }

    /// The overlay that dims the app behind a dialog.
    pub fn scrim(&self) -> Rgba {
        if self.dark {
            rgba(0x00000099)
        } else {
            rgba(0x1f232966)
        }
    }
}
