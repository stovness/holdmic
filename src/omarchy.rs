//! The Omarchy bar widget: install it into the user's plugin directory.
//!
//! Packages ship the plugin in `/usr/share/holdmic/omarchy-plugin`; a per-user
//! install puts it in `~/.local/share/holdmic/omarchy-plugin`. `holdmic
//! omarchy-plugin` copies it to Omarchy's plugin directory and enables it.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::{self, OMARCHY_PLUGIN_DIR, OMARCHY_PLUGIN_ID};

/// Where the bundled plugin may live, most specific first.
pub fn candidates(exe: &Path) -> Vec<PathBuf> {
    let mut list = vec![Path::new("/usr/share/holdmic").join(OMARCHY_PLUGIN_DIR)];
    if let Some(bin_dir) = exe.parent() {
        list.push(bin_dir.join(OMARCHY_PLUGIN_DIR));
        if let Some(prefix) = bin_dir.parent() {
            list.push(prefix.join("share/holdmic").join(OMARCHY_PLUGIN_DIR));
        }
    }
    list
}

/// The first candidate that actually contains a plugin.
fn plugin_source() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|err| format!("cannot locate the binary: {err}"))?;
    for candidate in candidates(&exe) {
        if candidate.join("manifest.json").is_file() {
            return Ok(candidate);
        }
    }
    let looked_in: Vec<String> = candidates(&exe)
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    Err(format!(
        "the Omarchy plugin is not installed (looked in {})",
        looked_in.join(", ")
    ))
}

/// Omarchy's plugin directory for this user.
pub fn destination() -> PathBuf {
    config::xdg_config_home()
        .join("omarchy/plugins")
        .join(OMARCHY_PLUGIN_ID)
}

/// Install the plugin, then let Omarchy enable it.
pub fn install() -> Result<(), String> {
    let source = plugin_source()?;
    let destination = destination();
    copy_plugin(&source, &destination)?;

    let status = Command::new("omarchy")
        .args(["plugin", "enable", OMARCHY_PLUGIN_ID])
        .status()
        .map_err(|err| format!("cannot run omarchy: {err}"))?;
    if !status.success() {
        return Err(format!(
            "omarchy plugin enable {OMARCHY_PLUGIN_ID} failed ({status})"
        ));
    }
    println!("Omarchy bar widget installed and enabled.");
    Ok(())
}

/// Copy the plugin files to `destination`, without any tests directory.
pub fn copy_plugin(source: &Path, destination: &Path) -> Result<(), String> {
    if destination.exists() {
        std::fs::remove_dir_all(destination)
            .map_err(|err| format!("cannot replace {}: {err}", destination.display()))?;
    }
    std::fs::create_dir_all(destination)
        .map_err(|err| format!("cannot create {}: {err}", destination.display()))?;
    let entries = std::fs::read_dir(source)
        .map_err(|err| format!("cannot read {}: {err}", source.display()))?;
    for entry in entries {
        let entry = entry.map_err(|err| format!("cannot read {}: {err}", source.display()))?;
        if entry.file_name() == "tests" {
            continue;
        }
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let target = destination.join(entry.file_name());
        std::fs::copy(&path, &target)
            .map_err(|err| format!("cannot copy {}: {err}", path.display()))?;
    }
    Ok(())
}
