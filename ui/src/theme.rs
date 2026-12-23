//! The theme of the whole OS, as chosen in Settings > Personalization.
//!
//! Settings writes `~/.config/zohara/theme.json`; this reads it, paints the app in those colours and repaints when the
//! file or the system's light/dark choice changes. It never writes the file.

use gtk::gio;
use gtk::prelude::*;
use libadwaita as adw;
use serde::Deserialize;
use std::path::PathBuf;

const DARK_BACKGROUND: &str = "#1a1a1e";
const LIGHT_BACKGROUND: &str = "#f3f3f6";
const DARK_TEXT: Rgb = Rgb(0x16, 0x16, 0x1a);
const WHITE: Rgb = Rgb(255, 255, 255);
const BLACK: Rgb = Rgb(0, 0, 0);

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ThemeConfig {
    pub accent: String,
    pub background: String,
    pub transparency: bool,
    /// "system", "dark", "light" or "custom".
    pub mode: String,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            accent: "#4c8dff".into(),
            background: DARK_BACKGROUND.into(),
            transparency: false,
            mode: "system".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// `#rgb` or `#rrggbb`.
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.trim().strip_prefix('#')?;
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let part = |i: usize, len: usize| u8::from_str_radix(&hex[i * len..(i + 1) * len].repeat(3 - len), 16).ok();
        let len = match hex.len() {
            3 => 1,
            6 => 2,
            _ => return None,
        };
        Some(Rgb(part(0, len)?, part(1, len)?, part(2, len)?))
    }

    /// Moved `amount` (0 to 1) of the way to `other`.
    pub fn mix(self, other: Self, amount: f32) -> Self {
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * amount).round() as u8;
        Rgb(m(self.0, other.0), m(self.1, other.1), m(self.2, other.2))
    }

    fn is_light(self) -> bool {
        0.299 * self.0 as f32 + 0.587 * self.1 as f32 + 0.114 * self.2 as f32 > 140.0
    }

    /// The WCAG contrast between two colours, 1 to 21.
    pub fn contrast(self, other: Self) -> f32 {
        let luminance = |c: Rgb| {
            let f = |v: u8| {
                let v = v as f32 / 255.0;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * f(c.0) + 0.7152 * f(c.1) + 0.0722 * f(c.2)
        };
        let (a, b) = (luminance(self), luminance(other));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}

impl std::fmt::Display for Rgb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
}

/// The colours to paint with. No GTK in here, so an app with another toolkit can use it too.
#[derive(Debug, Clone, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub background: Rgb,
    pub text: Rgb,
    /// Popovers and dialogs, a little above the window.
    pub raised: Rgb,
    /// Filled buttons, with `on_accent` on top.
    pub accent: Rgb,
    pub on_accent: Rgb,
    /// The accent as text on the window: moved away from the background until it can be read.
    pub accent_text: Rgb,
}

impl Palette {
    pub fn new(config: &ThemeConfig, system_dark: bool) -> Self {
        let dark_default = Rgb::parse(DARK_BACKGROUND).unwrap_or(BLACK);
        let light_default = Rgb::parse(LIGHT_BACKGROUND).unwrap_or(WHITE);
        let picked = Rgb::parse(&config.background).unwrap_or(dark_default);
        let was_picked = picked != dark_default;
        let background = match config.mode.as_str() {
            "custom" => picked,
            // A background picked earlier stays only when it fits the mode.
            "light" if was_picked && picked.is_light() => picked,
            "light" => light_default,
            "dark" if !picked.is_light() => picked,
            "dark" => dark_default,
            _ if was_picked => picked,
            _ if system_dark => dark_default,
            _ => light_default,
        };
        let dark = !background.is_light();
        let text = if dark { WHITE } else { DARK_TEXT };
        let accent = Rgb::parse(&config.accent).unwrap_or(Rgb(0x4c, 0x8d, 0xff));
        let on_accent = if accent.contrast(WHITE) >= 3.0 { WHITE } else { DARK_TEXT };
        let accent_text = (0..=20)
            .map(|step| accent.mix(if dark { WHITE } else { BLACK }, step as f32 * 0.05))
            .find(|c| c.contrast(background) >= 4.5)
            .unwrap_or(text);
        let raised = if dark { background.mix(text, 0.07) } else { background.mix(WHITE, 0.7) };
        Self { dark, background, text, raised, accent, on_accent, accent_text }
    }
}

fn css(p: &Palette, transparency: bool) -> String {
    let (bg, fg, raised) = (p.background, p.text, p.raised);
    let opacity = if transparency { 0.82 } else { 1.0 };
    format!(
        "@define-color window_bg_color {bg}; @define-color window_fg_color {fg}; @define-color accent_color {accent_text};
@define-color accent_bg_color {accent}; @define-color accent_fg_color {on_accent};
:root {{ --accent-bg-color: {accent}; --accent-fg-color: {on_accent}; --accent-color: {accent_text}; }}
window {{
  --window-bg-color: {bg}; --window-fg-color: {fg}; --view-bg-color: {bg}; --view-fg-color: {fg};
  --headerbar-bg-color: {bg}; --headerbar-fg-color: {fg}; --headerbar-backdrop-color: {bg};
  --sidebar-bg-color: {bg}; --sidebar-fg-color: {fg}; --sidebar-backdrop-color: {bg};
  --card-fg-color: {fg}; --popover-bg-color: {raised}; --popover-fg-color: {fg};
  --dialog-bg-color: {raised}; --dialog-fg-color: {fg};
}}
window.background {{ background-color: alpha({bg}, {opacity}); }}
",
        accent = p.accent,
        on_accent = p.on_accent,
        accent_text = p.accent_text,
    )
}

fn config_path() -> PathBuf {
    gtk::glib::user_config_dir().join("zohara").join("theme.json")
}

pub fn load() -> ThemeConfig {
    std::fs::read_to_string(config_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn paint(provider: &gtk::CssProvider) {
    let config = load();
    let manager = adw::StyleManager::default();
    // libadwaita draws its own widgets from its own palette: it follows the system only when we do too.
    let follows_system = !matches!(config.mode.as_str(), "dark" | "light" | "custom")
        && Rgb::parse(&config.background) == Rgb::parse(DARK_BACKGROUND);
    manager.set_color_scheme(if follows_system {
        adw::ColorScheme::Default
    } else if Palette::new(&config, true).dark {
        adw::ColorScheme::ForceDark
    } else {
        adw::ColorScheme::ForceLight
    });
    provider.load_from_string(&css(&Palette::new(&config, manager.is_dark()), config.transparency));
}

pub(crate) fn apply(display: &gtk::gdk::Display) {
    let provider = gtk::CssProvider::new();
    paint(&provider);
    gtk::style_context_add_provider_for_display(display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);

    let p = provider.clone();
    adw::StyleManager::default().connect_dark_notify(move |_| paint(&p));

    let file = gio::File::for_path(config_path());
    if let Ok(monitor) = file.monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE) {
        monitor.connect_changed(move |_, _, _, event| {
            // Settings empties the file before it writes it; wait until the writing is done.
            if !matches!(event, gio::FileMonitorEvent::Changed | gio::FileMonitorEvent::Created) {
                paint(&provider);
            }
        });
        // The app watches for as long as it runs.
        std::mem::forget(monitor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(mode: &str, background: &str) -> ThemeConfig {
        ThemeConfig { mode: mode.into(), background: background.into(), ..ThemeConfig::default() }
    }

    #[test]
    fn follows_the_system_unless_told_otherwise() {
        let system = ThemeConfig::default();
        assert!(Palette::new(&system, true).dark);
        assert!(!Palette::new(&system, false).dark);
        assert!(Palette::new(&config("dark", DARK_BACKGROUND), false).dark);
        assert!(!Palette::new(&config("light", DARK_BACKGROUND), true).dark);
        assert!(Palette::new(&config("system", "#0a0e17"), false).dark, "a picked background wins");
        assert!(!Palette::new(&config("light", "#0a0e17"), true).dark, "light stays light");
        assert_eq!(Palette::new(&config("light", "#e0e7ff"), true).background, Rgb(0xe0, 0xe7, 0xff));
    }

    #[test]
    fn every_accent_can_be_read() {
        for accent in ["#4c8dff", "#ffd400", "#000000", "#ffffff", "#c42b1c", "#00b294", "nonsense"] {
            for dark in [true, false] {
                let p = Palette::new(&ThemeConfig { accent: accent.into(), ..ThemeConfig::default() }, dark);
                assert!(p.accent_text.contrast(p.background) >= 4.5, "{accent} as text, dark: {dark}");
                assert!(p.on_accent.contrast(p.accent) >= 3.0, "text on {accent}");
            }
        }
    }

    #[test]
    fn colours() {
        assert_eq!(Rgb::parse("#fff"), Some(WHITE));
        assert_eq!(Rgb::parse("#4c8dff"), Some(Rgb(0x4c, 0x8d, 0xff)));
        for bad in ["", "#", "4c8dff", "#12345", "#gggggg", "#ééé"] {
            assert_eq!(Rgb::parse(bad), None, "{bad}");
        }
        assert_eq!(Rgb(1, 2, 255).to_string(), "#0102ff");
    }

    #[test]
    fn a_theme_file_with_missing_parts_still_loads() {
        let c: ThemeConfig = serde_json::from_str(r##"{"accent":"#c42b1c"}"##).unwrap();
        assert_eq!((c.accent.as_str(), c.mode.as_str()), ("#c42b1c", "system"));
    }
}
