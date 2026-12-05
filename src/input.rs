//! evdev input listener.
//!
//! Every `/dev/input/event*` node that reports `EV_KEY` is read, never grabbed,
//! so keys and mouse buttons keep working in every other application. Devices
//! are rescanned on hotplug (inotify on `/dev/input`) and on a slow timer, which
//! covers wireless dongles waking up and re-creating their event node.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use evdev::{Device, EventType};
use inotify::{Inotify, WatchMask};
use serde::Serialize;


const INPUT_DIR: &str = "/dev/input";
/// Where the kernel describes input devices without opening them.
const SYSFS_INPUT: &str = "/sys/class/input";
/// Safety-net rescan interval; hotplug normally reacts immediately.
const RESCAN: Duration = Duration::from_secs(3);

/// Identity of the device an event came from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceDesc {
    pub name: Option<String>,
    pub phys: Option<String>,
    pub uniq: Option<String>,
}

/// Something the input threads saw.
#[derive(Debug, Clone)]
pub enum InputEvent {
    /// A key or button change; autorepeat already filtered out.
    Key { code: u16, down: bool, device: DeviceDesc },
    /// Device count or access status changed.
    Status(InputStatus),
}

/// A key device that exists but could not be opened.
///
/// Most often the node belongs to a group the user is not in: openrazer puts
/// Razer devices in its own `openrazer` group, so `input` is not enough.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UnreadableDevice {
    /// Name read from sysfs, so it works without opening the node.
    pub name: String,
    /// Owning group of the device node, when it could be resolved.
    pub group: Option<String>,
    /// Error text, including the errno, for failures that are not about groups.
    pub error: String,
    /// True when the node was refused with EACCES.
    #[serde(skip)]
    pub permission_denied: bool,
}

/// A key device that is being read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeviceEntry {
    pub name: String,
    /// Group that owns the node, e.g. `input` or `openrazer`.
    pub group: Option<String>,
}

/// What the GUI shows in its diagnostics and permission banner.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputStatus {
    /// Key devices that are being read.
    pub devices: usize,
    /// Names and owning groups of the readable devices.
    pub readable: Vec<DeviceEntry>,
    /// Key devices that exist but cannot be opened.
    pub unreadable: Vec<UnreadableDevice>,
    /// Scanning problem, e.g. `/dev/input` is missing.
    pub error: Option<String>,
}

/// A device the listener has open, with the description shown in the UI.
struct OpenDevice {
    alive: Arc<AtomicBool>,
    entry: DeviceEntry,
}

/// Handle used by the rest of the app.
#[derive(Clone)]
pub struct InputHandle {
    tx: Sender<Ctl>,
}

impl InputHandle {
    /// Force a rescan (used after the user fixes permissions).
    pub fn rescan(&self) {
        let _ = self.tx.send(Ctl::Hotplug);
    }
}

enum Ctl {
    Hotplug,
    Closed(PathBuf),
}

/// Start reading input devices. `emit` is called from the listener threads.
pub fn spawn<F>(emit: F) -> InputHandle
where
    F: Fn(InputEvent) + Send + Sync + 'static,
{
    let (tx, rx) = mpsc::channel();
    let emit = Arc::new(emit);
    let handle = InputHandle { tx: tx.clone() };
    thread::Builder::new()
        .name("holdmic-input".into())
        .spawn(move || {
            let ctl = tx.clone();
            thread::Builder::new()
                .name("holdmic-hotplug".into())
                .spawn(move || watch_hotplug(ctl))
                .ok();
            manager(rx, tx, emit)
        })
        .expect("spawn input thread");
    handle
}

fn manager<F>(rx: mpsc::Receiver<Ctl>, ctl: Sender<Ctl>, emit: Arc<F>)
where
    F: Fn(InputEvent) + Send + Sync + 'static,
{
    let mut open: HashMap<PathBuf, OpenDevice> = HashMap::new();
    let mut last_status = InputStatus::default();
    let mut dirty = true;
    let mut next_rescan = Instant::now();

    loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(Ctl::Hotplug) => dirty = true,
            Ok(Ctl::Closed(path)) => {
                open.remove(&path);
                dirty = true;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }

        if dirty || Instant::now() >= next_rescan {
            next_rescan = Instant::now() + RESCAN;
            dirty = false;
            let status = scan(&mut open, &emit, &ctl);
            if status != last_status {
                emit(InputEvent::Status(status.clone()));
                last_status = status;
            }
        }
    }
}

/// Open every readable key device that matches the filter.
fn scan<F>(
    open: &mut HashMap<PathBuf, OpenDevice>,
    emit: &Arc<F>,
    ctl: &Sender<Ctl>,
) -> InputStatus
where
    F: Fn(InputEvent) + Send + Sync + 'static,
{
    // Forget devices whose node disappeared.
    open.retain(|path, device| {
        if path.exists() {
            true
        } else {
            device.alive.store(false, Ordering::Relaxed);
            false
        }
    });

    let mut paths = match std::fs::read_dir(INPUT_DIR) {
        Ok(dir) => dir
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .map(|name| name.starts_with("event"))
                    .unwrap_or(false)
            })
            .collect::<Vec<_>>(),
        Err(err) => {
            return InputStatus {
                devices: 0,
                readable: Vec::new(),
                unreadable: Vec::new(),
                error: Some(format!("cannot list {INPUT_DIR}: {err}")),
            }
        }
    };
    paths.sort();

    let mut unreadable = Vec::new();
    for path in paths {
        if open.contains_key(&path) {
            continue;
        }
        let device = match Device::open(&path) {
            Ok(device) => device,
            Err(err) => {
                if let Some(entry) = unreadable_entry(Path::new(SYSFS_INPUT), &path, &err) {
                    unreadable.push(entry);
                }
                continue;
            }
        };
        if !device.supported_events().contains(EventType::KEY) {
            continue;
        }
        let entry = DeviceEntry {
            name: device
                .name()
                .map(|name| name.to_string())
                .unwrap_or_else(|| path.display().to_string()),
            group: owning_group(&path),
        };
        let alive = Arc::new(AtomicBool::new(true));
        open.insert(
            path.clone(),
            OpenDevice {
                alive: alive.clone(),
                entry,
            },
        );
        spawn_reader(device, alive, emit.clone(), ctl.clone(), path);
    }

    let devices = open.len();
    let error = if devices == 0 && unreadable.is_empty() {
        Some(format!("no readable key devices in {INPUT_DIR}"))
    } else {
        None
    };
    let readable = readable_from(open);
    InputStatus {
        devices,
        readable,
        unreadable,
        error,
    }
}

/// Information the kernel exposes about an event node without opening it.
struct NodeInfo {
    name: Option<String>,
    has_keys: bool,
}

fn sysfs_info(base: &Path, event: &Path) -> Option<NodeInfo> {
    let node = event.file_name()?.to_str()?;
    let dir = base.join(node).join("device");
    let capabilities = std::fs::read_to_string(dir.join("capabilities/key")).ok()?;
    Some(NodeInfo {
        name: read_trim(&dir.join("name")),
        has_keys: has_key_bits(&capabilities),
    })
}

fn read_trim(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let text = text.trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

/// The kernel prints the key capability bitmap as words of hex digits.
fn has_key_bits(capabilities: &str) -> bool {
    capabilities
        .split_whitespace()
        .any(|word| word.bytes().any(|byte| byte != b'0'))
}

/// Descriptions of the open devices. Derived from the open map so a rescan
/// never drops devices that were opened earlier.
fn readable_from(open: &HashMap<PathBuf, OpenDevice>) -> Vec<DeviceEntry> {
    let mut readable: Vec<DeviceEntry> = open.values().map(|device| device.entry.clone()).collect();
    readable.sort_by_key(|device| device.name.to_lowercase());
    readable
}

/// Describe a node that could not be opened, if it is a key device we care about.
fn unreadable_entry(
    sysfs_base: &Path,
    path: &Path,
    err: &io::Error,
) -> Option<UnreadableDevice> {
    let info = sysfs_info(sysfs_base, path)?;
    // Devices without key codes (pointer and sensor nodes) are not our business.
    if !info.has_keys {
        return None;
    }
    let name = info.name.unwrap_or_else(|| {
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string())
    });
    let permission_denied = err.kind() == io::ErrorKind::PermissionDenied;
    Some(UnreadableDevice {
        name,
        group: if permission_denied {
            owning_group(path)
        } else {
            None
        },
        error: err.to_string(),
        permission_denied,
    })
}

/// Group that owns a device node, e.g. `input` or `openrazer`.
fn owning_group(path: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let gid = std::fs::metadata(path).ok()?.gid();
    group_name(gid)
}

fn group_name(gid: u32) -> Option<String> {
    let mut buffer = vec![0 as libc::c_char; 4096];
    // SAFETY: getgrgid_r writes into the caller provided buffers only.
    unsafe {
        let mut entry: libc::group = std::mem::zeroed();
        let mut result: *mut libc::group = std::ptr::null_mut();
        let rc = libc::getgrgid_r(
            gid as libc::gid_t,
            &mut entry,
            buffer.as_mut_ptr(),
            buffer.len(),
            &mut result,
        );
        if rc != 0 || result.is_null() || entry.gr_name.is_null() {
            return None;
        }
        std::ffi::CStr::from_ptr(entry.gr_name)
            .to_str()
            .ok()
            .map(str::to_string)
    }
}

/// Banner text for devices that cannot be read: one line per owning group with
/// the exact command, or the errno text when the group is not the problem.
pub fn access_message(unreadable: &[UnreadableDevice]) -> String {
    let mut groups: Vec<(String, Vec<&str>)> = Vec::new();
    let mut other: Vec<String> = Vec::new();
    for device in unreadable {
        match (device.permission_denied, device.group.as_deref()) {
            (true, Some(group)) if !group.is_empty() => {
                match groups.iter_mut().find(|(name, _)| name == group) {
                    Some((_, names)) => names.push(&device.name),
                    None => groups.push((group.to_string(), vec![&device.name])),
                }
            }
            _ => other.push(format!("Can't read {}: {}", device.name, device.error)),
        }
    }
    let mut lines: Vec<String> = groups
        .into_iter()
        .map(|(group, names)| {
            format!(
                "Can't read {} (group {group}): sudo usermod -aG {group} $USER, then log out and back in.",
                names.join(", ")
            )
        })
        .collect();
    lines.extend(other);
    lines.join("\n")
}

fn spawn_reader<F>(mut device: Device, alive: Arc<AtomicBool>, emit: Arc<F>, ctl: Sender<Ctl>, path: PathBuf)
where
    F: Fn(InputEvent) + Send + Sync + 'static,
{
    let desc = DeviceDesc {
        name: device.name().map(|name| name.to_string()),
        phys: device.physical_path().map(|phys| phys.to_string()),
        uniq: device.unique_name().map(|uniq| uniq.to_string()),
    };
    thread::Builder::new()
        .name("holdmic-evdev".into())
        .spawn(move || {
            loop {
                if !alive.load(Ordering::Relaxed) {
                    break;
                }
                match device.fetch_events() {
                    Ok(events) => {
                        for event in events {
                            if event.event_type() != EventType::KEY {
                                continue;
                            }
                            // 0 = released, 1 = pressed, 2 = autorepeat (ignored).
                            let value = event.value();
                            if value != 0 && value != 1 {
                                continue;
                            }
                            emit(InputEvent::Key {
                                code: event.code(),
                                down: value == 1,
                                device: desc.clone(),
                            });
                        }
                    }
                    Err(_) => break,
                }
            }
            alive.store(false, Ordering::Relaxed);
            let _ = ctl.send(Ctl::Closed(path));
        })
        .ok();
}

/// Tell the manager when event nodes come and go.
///
/// If inotify is unavailable the periodic rescan still picks devices up.
fn watch_hotplug(ctl: Sender<Ctl>) {
    let mut inotify = match Inotify::init() {
        Ok(inotify) => inotify,
        Err(_) => return,
    };
    let mask = WatchMask::CREATE
        | WatchMask::DELETE
        | WatchMask::MOVED_TO
        | WatchMask::MOVED_FROM
        | WatchMask::ATTRIB
        | WatchMask::DELETE_SELF;
    if inotify.watches().add(INPUT_DIR, mask).is_err() {
        return;
    }
    let mut buffer = [0u8; 4096];
    loop {
        match inotify.read_events_blocking(&mut buffer) {
            Ok(events) => {
                let mut relevant = false;
                for event in events {
                    match event.name {
                        Some(name) if name.to_string_lossy().starts_with("event") => relevant = true,
                        Some(_) => {}
                        None => relevant = true,
                    }
                }
                if relevant {
                    // Give the kernel a moment to finish creating the node.
                    thread::sleep(Duration::from_millis(50));
                    if ctl.send(Ctl::Hotplug).is_err() {
                        return;
                    }
                }
            }
            Err(_) => {
                thread::sleep(Duration::from_secs(1));
                if ctl.send(Ctl::Hotplug).is_err() {
                    return;
                }
            }
        }
    }
}
