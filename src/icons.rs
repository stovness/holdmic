//! Tray pixmaps, rendered from the SVGs in `data/icons` by `build.rs`.

use ksni::Icon;

use crate::tray::TrayState;

/// Sizes embedded for the status notifier item.
pub const SIZES: [i32; 3] = [22, 32, 48];

fn data(state: &str, size: i32) -> &'static [u8] {
    macro_rules! blob {
        ($name:literal, $size:literal) => {
            include_bytes!(concat!(env!("OUT_DIR"), "/tray-", $name, "-", $size, ".argb")) as &[u8]
        };
    }
    match (state, size) {
        ("live", 22) => blob!("live", "22"),
        ("live", 32) => blob!("live", "32"),
        ("live", 48) => blob!("live", "48"),
        ("muted", 22) => blob!("muted", "22"),
        ("muted", 32) => blob!("muted", "32"),
        ("muted", 48) => blob!("muted", "48"),
        ("off", 22) => blob!("off", "22"),
        ("off", 32) => blob!("off", "32"),
        _ => blob!("off", "48"),
    }
}

/// ARGB pixmaps for one tray state.
pub fn tray_pixmaps(state: TrayState) -> Vec<Icon> {
    let name = match state {
        TrayState::Live => "live",
        TrayState::Muted => "muted",
        TrayState::Off => "off",
    };
    SIZES
        .iter()
        .map(|size| Icon {
            width: *size,
            height: *size,
            data: data(name, *size).to_vec(),
        })
        .collect()
}
