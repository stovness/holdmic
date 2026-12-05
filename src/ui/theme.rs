//! Omarchy theme integration.
//!
//! Omarchy resolves the active theme into a directory with a flat `colors.toml`
//! and an optional `shell.toml`. When that directory exists HoldMic tints
//! libadwaita with those colours, forces light/dark from `mode`, and follows
//! theme switches live by watching the theme directory and its parent.
//!
//! Outside Omarchy (no colours file) nothing is installed and plain libadwaita
//! keeps following the system.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use serde::Deserialize;

/// Point at a directory with colors.toml for testing; unset in normal use.
pub const ENV_THEME_DIR: &str = "HOLDMIC_OMARCHY_THEME_DIR";

/// Brand colours used when the theme colour is not readable on its background.
pub const BRAND_LIVE: &str = "#2ee59d";
pub const BRAND_MUTED: &str = "#ff5a6e";

/// Called with the active palette, or `None` when there is no Omarchy theme.
pub type ThemeCallback = Rc<dyn Fn(Option<&Palette>)>;

/// Minimum contrast between the badge colour and the window background.
const MIN_CONTRAST: f64 = 3.0;
/// Debounce for theme switch events.
const RELOAD_DELAY: Duration = Duration::from_millis(150);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Dark,
    Light,
}

/// The colours HoldMic cares about, all normalised to `#rrggbb`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub mode: Mode,
    pub accent: String,
    pub selection: String,
    pub muted: String,
    pub background: String,
    pub dark_background: String,
    pub darker_background: String,
    pub lighter_background: String,
    pub foreground: String,
    pub dark_foreground: String,
    pub light_foreground: String,
    pub bright_foreground: String,
    pub red: String,
    pub green: String,
    pub yellow: String,
    pub orange: String,
    pub blue: String,
    pub cyan: String,
    pub magenta: String,
    pub font_family: Option<String>,
}

#[derive(Deserialize)]
struct ColoursFile {
    mode: Option<String>,
    accent: Option<String>,
    selection: Option<String>,
    muted: Option<String>,
    background: Option<String>,
    dark_background: Option<String>,
    darker_background: Option<String>,
    lighter_background: Option<String>,
    foreground: Option<String>,
    dark_foreground: Option<String>,
    light_foreground: Option<String>,
    bright_foreground: Option<String>,
    red: Option<String>,
    green: Option<String>,
    yellow: Option<String>,
    orange: Option<String>,
    blue: Option<String>,
    cyan: Option<String>,
    magenta: Option<String>,
}

#[derive(Deserialize)]
struct ShellFile {
    font: Option<FontSection>,
}

#[derive(Deserialize)]
struct FontSection {
    family: Option<String>,
}

impl Palette {
    /// Parse `colors.toml` and the optional `shell.toml` from the same theme.
    pub fn parse(colors: &str, shell: Option<&str>) -> Result<Self, String> {
        let file: ColoursFile =
            toml::from_str(colors).map_err(|err| format!("cannot parse colors.toml: {err}"))?;
        let mode = match file.mode.as_deref() {
            Some("light") => Mode::Light,
            Some("dark") | None => Mode::Dark,
            Some(other) => return Err(format!("unknown theme mode {other:?}")),
        };
        let background = required(file.background, "background")?;
        let foreground = required(file.foreground, "foreground")?;
        let accent = required(file.accent, "accent")?;
        let muted = required(file.muted, "muted")?;
        let selection = optional(file.selection).unwrap_or_else(|| accent.clone());
        let dark_background =
            optional(file.dark_background).unwrap_or_else(|| background.clone());
        let darker_background =
            optional(file.darker_background).unwrap_or_else(|| dark_background.clone());
        let lighter_background =
            optional(file.lighter_background).unwrap_or_else(|| background.clone());
        let dark_foreground = optional(file.dark_foreground).unwrap_or_else(|| foreground.clone());
        let light_foreground =
            optional(file.light_foreground).unwrap_or_else(|| foreground.clone());
        let bright_foreground =
            optional(file.bright_foreground).unwrap_or_else(|| foreground.clone());
        let red = required(file.red, "red")?;
        let green = optional(file.green).unwrap_or_else(|| accent.clone());
        let yellow = optional(file.yellow).unwrap_or_else(|| accent.clone());
        let orange = optional(file.orange).unwrap_or_else(|| accent.clone());
        let blue = optional(file.blue).unwrap_or_else(|| accent.clone());
        let cyan = optional(file.cyan).unwrap_or_else(|| accent.clone());
        let magenta = optional(file.magenta).unwrap_or_else(|| accent.clone());
        let font_family = shell
            .and_then(|text| toml::from_str::<ShellFile>(text).ok())
            .and_then(|file| file.font)
            .and_then(|font| font.family)
            .map(|family| family.trim().to_string())
            .filter(|family| !family.is_empty());

        Ok(Self {
            mode,
            accent,
            selection,
            muted,
            background,
            dark_background,
            darker_background,
            lighter_background,
            foreground,
            dark_foreground,
            light_foreground,
            bright_foreground,
            red,
            green,
            yellow,
            orange,
            blue,
            cyan,
            magenta,
            font_family,
        })
    }

    /// CSS that overrides the libadwaita named colours.
    pub fn css(&self) -> String {
        let shade = format!("alpha({}, 0.4)", self.muted);
        let dim = self.dim_colour();
        let mut css = String::new();
        for (name, value) in [
            ("accent_bg_color", &self.accent),
            ("accent_color", &self.accent),
            ("accent_fg_color", &self.background),
            ("window_bg_color", &self.background),
            ("window_fg_color", &self.foreground),
            ("view_bg_color", &self.dark_background),
            ("view_fg_color", &self.foreground),
            ("card_bg_color", &self.lighter_background),
            ("card_fg_color", &self.foreground),
            ("headerbar_bg_color", &self.lighter_background),
            ("headerbar_fg_color", &self.foreground),
            ("popover_bg_color", &self.lighter_background),
            ("popover_fg_color", &self.foreground),
            ("dialog_bg_color", &self.lighter_background),
            ("dialog_fg_color", &self.foreground),
            ("sidebar_bg_color", &self.dark_background),
            ("sidebar_fg_color", &self.foreground),
            ("secondary_sidebar_bg_color", &self.darker_background),
            ("secondary_sidebar_fg_color", &self.foreground),
            ("selection_bg_color", &self.selection),
            ("selection_fg_color", &self.foreground),
            ("borders", &self.muted),
            ("destructive_bg_color", &self.red),
            ("destructive_color", &self.red),
            ("destructive_fg_color", &self.background),
            ("error_bg_color", &self.red),
            ("error_color", &self.red),
            ("success_bg_color", &self.green),
            ("success_color", &self.green),
            ("success_fg_color", &self.background),
            ("warning_bg_color", &self.yellow),
            ("warning_color", &self.yellow),
            ("warning_fg_color", &self.background),
            ("scrollbar_outline_color", &self.lighter_background),
            // Colours the terminal panel uses directly.
            ("omarchy_bg", &self.background),
            ("omarchy_bg_dark", &self.dark_background),
            ("omarchy_bg_light", &self.lighter_background),
            ("omarchy_fg", &self.foreground),
            ("omarchy_dim", &dim),
            ("omarchy_muted", &self.muted),
            ("omarchy_selection", &self.selection),
            ("omarchy_accent", &self.accent),
            ("omarchy_red", &self.red),
        ] {
            css.push_str(&format!("@define-color {name} {value};\n"));
        }
        css.push_str(&format!("@define-color card_shade_color {shade};\n"));
        css.push_str(&format!("@define-color headerbar_shade_color {shade};\n"));
        css.push_str(&format!("@define-color popover_shade_color {shade};\n"));
        css
    }

    /// Dim text colour, mixed towards the foreground until it reaches 3:1
    /// against the window background.
    pub fn dim_colour(&self) -> String {
        let readable_on_background = |colour: &str| {
            contrast_ratio(colour, &self.background)
                .map(|ratio| ratio >= MIN_CONTRAST)
                .unwrap_or(false)
        };
        if readable_on_background(&self.dark_foreground) {
            return self.dark_foreground.clone();
        }
        let Some(dim) = rgb(&self.dark_foreground) else {
            return self.foreground.clone();
        };
        let Some(fg) = rgb(&self.foreground) else {
            return self.foreground.clone();
        };
        for step in 1..=10 {
            let t = f64::from(step) / 10.0;
            let mixed = format!(
                "#{:02x}{:02x}{:02x}",
                channel_byte(mix(dim.0, fg.0, t)),
                channel_byte(mix(dim.1, fg.1, t)),
                channel_byte(mix(dim.2, fg.2, t))
            );
            if readable_on_background(&mixed) {
                return mixed;
            }
        }
        self.foreground.clone()
    }

    /// Colour for the live badge: the theme accent when it reads well.
    pub fn live_colour(&self) -> String {
        readable(&self.accent, &self.background).unwrap_or_else(|| BRAND_LIVE.to_string())
    }

    /// Colour for the muted badge: the theme red when it reads well.
    pub fn muted_colour(&self) -> String {
        readable(&self.red, &self.background).unwrap_or_else(|| BRAND_MUTED.to_string())
    }
}

fn required(value: Option<String>, name: &str) -> Result<String, String> {
    match value {
        Some(value) => normalise(&value).ok_or_else(|| format!("{name} is not a hex colour: {value}")),
        None => Err(format!("colors.toml is missing {name}")),
    }
}

fn optional(value: Option<String>) -> Option<String> {
    value.and_then(|value| normalise(&value))
}

fn normalise(value: &str) -> Option<String> {
    let hex = value.trim().trim_start_matches('#');
    let expanded = match hex.len() {
        3 => hex.chars().flat_map(|c| [c, c]).collect::<String>(),
        6 => hex.to_string(),
        _ => return None,
    };
    if !expanded.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("#{}", expanded.to_ascii_lowercase()))
}

/// Parse a `#rrggbb` colour into components in the 0..1 range.
pub fn rgb(value: &str) -> Option<(f64, f64, f64)> {
    let hex = normalise(value)?;
    let channel = |start: usize| u8::from_str_radix(&hex[start..start + 2], 16).ok().map(|v| f64::from(v) / 255.0);
    Some((channel(1)?, channel(3)?, channel(5)?))
}

/// Mix `foreground` into `background` by `amount` (0..1), as a hex colour.
pub fn blend(background: &str, foreground: &str, amount: f64) -> Option<String> {
    let (br, bg, bb) = rgb(background)?;
    let (fr, fg, fb) = rgb(foreground)?;
    let t = amount.clamp(0.0, 1.0);
    Some(format!(
        "#{:02x}{:02x}{:02x}",
        channel_byte(mix(br, fr, t)),
        channel_byte(mix(bg, fg, t)),
        channel_byte(mix(bb, fb, t))
    ))
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn channel_byte(value: f64) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn relative_luminance(value: &str) -> Option<f64> {
    let (r, g, b) = rgb(value)?;
    let linear = |channel: f64| {
        if channel <= 0.039_28 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    Some(0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b))
}

/// WCAG contrast ratio between two colours.
pub fn contrast_ratio(first: &str, second: &str) -> Option<f64> {
    let a = relative_luminance(first)?;
    let b = relative_luminance(second)?;
    let (lighter, darker) = if a > b { (a, b) } else { (b, a) };
    Some((lighter + 0.05) / (darker + 0.05))
}

/// The colour itself when it is readable on `background`, otherwise `None`.
fn readable(colour: &str, background: &str) -> Option<String> {
    match contrast_ratio(colour, background) {
        Some(ratio) if ratio >= MIN_CONTRAST => Some(colour.to_string()),
        _ => None,
    }
}

/// Directory of the active theme, or `None` outside Omarchy.
pub fn theme_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(ENV_THEME_DIR) {
        let dir = PathBuf::from(dir);
        return dir.is_dir().then_some(dir);
    }
    let home = std::env::var_os("HOME")?;
    let dir = PathBuf::from(home).join(".local/state/omarchy/current/theme");
    dir.is_dir().then_some(dir)
}

/// Read the active theme, if there is one.
pub fn load() -> Option<Palette> {
    let dir = theme_dir()?;
    let colors = std::fs::read_to_string(dir.join("colors.toml")).ok()?;
    let shell = std::fs::read_to_string(dir.join("shell.toml")).ok();
    Palette::parse(&colors, shell.as_deref()).ok()
}

struct Inner {
    provider: gtk::CssProvider,
    installed: Cell<bool>,
    current: RefCell<Option<Palette>>,
    on_change: ThemeCallback,
    pending: RefCell<Option<glib::SourceId>>,
}

/// Keeps the theme applied and watches for switches. Drop it to stop watching.
pub struct Theme {
    // Only held: dropping either stops the provider or the watchers.
    #[allow(dead_code)]
    inner: Rc<Inner>,
    #[allow(dead_code)]
    monitors: Vec<gio::FileMonitor>,
}

impl Theme {
    /// Apply the Omarchy theme now, then follow theme switches.
    pub fn install(on_change: ThemeCallback) -> Self {
        let inner = Rc::new(Inner {
            provider: gtk::CssProvider::new(),
            installed: Cell::new(false),
            current: RefCell::new(None),
            on_change,
            pending: RefCell::new(None),
        });
        apply(&inner);

        let mut monitors = Vec::new();
        if let Some(dir) = theme_dir() {
            let mut watched = vec![dir.clone()];
            if let Some(parent) = dir.parent() {
                watched.push(parent.to_path_buf());
            }
            for path in watched {
                let file = gio::File::for_path(&path);
                if let Ok(monitor) =
                    file.monitor_directory(gio::FileMonitorFlags::NONE, None::<&gio::Cancellable>)
                {
                    let inner = inner.clone();
                    monitor.connect_changed(move |_, _, _, _| schedule(&inner));
                    monitors.push(monitor);
                }
            }
        }
        Self { inner, monitors }
    }

}

fn apply(inner: &Rc<Inner>) {
    let palette = load();
    let Some(display) = gdk::Display::default() else {
        return;
    };
    if let Some(palette) = &palette {
        inner.provider.load_from_string(&palette.css());
        if !inner.installed.replace(true) {
            gtk::style_context_add_provider_for_display(
                &display,
                &inner.provider,
                gtk::STYLE_PROVIDER_PRIORITY_USER,
            );
        }
        let manager = adw::StyleManager::for_display(&display);
        manager.set_color_scheme(match palette.mode {
            Mode::Dark => adw::ColorScheme::ForceDark,
            Mode::Light => adw::ColorScheme::ForceLight,
        });
    }
    inner.current.replace(palette.clone());
    (inner.on_change)(palette.as_ref());
}

/// Debounce theme switches: several files change for one switch.
fn schedule(inner: &Rc<Inner>) {
    if let Some(id) = inner.pending.borrow_mut().take() {
        id.remove();
    }
    let pending_inner = inner.clone();
    let id = glib::timeout_add_local_once(RELOAD_DELAY, move || {
        pending_inner.pending.borrow_mut().take();
        apply(&pending_inner);
    });
    inner.pending.replace(Some(id));
}
