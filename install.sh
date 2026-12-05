#!/usr/bin/env bash
# HoldMic installer: one command, per user, no root files.
#
#   curl -fsSL https://raw.githubusercontent.com/stovness/holdmic/main/install.sh | bash
#
# Options: --uninstall, --purge (with --uninstall), --from-source.
# HOLDMIC_TARBALL=/path installs from a local tarball (testing).
set -euo pipefail

GH_OWNER="stovness"
PLUGIN_ID="io.github.stov.holdmic"
APP_ID="uk.stov.HoldMic"

HOME_DIR="${HOME:?HOME is not set}"
CONFIG_HOME="${XDG_CONFIG_HOME:-$HOME_DIR/.config}"
BIN_DIR="$HOME_DIR/.local/bin"
DESKTOP_DIR="$HOME_DIR/.local/share/applications"
ICON_DIR="$HOME_DIR/.local/share/icons/hicolor/scalable/apps"
PLUGIN_DIR="$CONFIG_HOME/omarchy/plugins/$PLUGIN_ID"
PLUGIN_SHARE="$HOME_DIR/.local/share/holdmic/omarchy-plugin"
RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"

say() { printf '%s\n' "$*"; }
die() { printf '%s\n' "$*" >&2; exit 1; }

UNINSTALL=0
PURGE=0
FROM_SOURCE=0
for arg in "$@"; do
  case "$arg" in
    --uninstall) UNINSTALL=1 ;;
    --purge) PURGE=1 ;;
    --from-source) FROM_SOURCE=1 ;;
    --help|-h)
      say "HoldMic installer."
      say "  bash install.sh              install or update"
      say "  bash install.sh --from-source  build from source"
      say "  bash install.sh --uninstall  remove HoldMic (keeps the config)"
      say "  bash install.sh --uninstall --purge  remove the config too"
      exit 0
      ;;
    *) die "Unknown option: $arg" ;;
  esac
done

if [ "$UNINSTALL" -eq 1 ]; then
  if [ -x "$BIN_DIR/holdmic" ]; then
    "$BIN_DIR/holdmic" ctl quit >/dev/null 2>&1 || true
  fi
  systemctl --user disable holdmic.service >/dev/null 2>&1 || true
  rm -f "$CONFIG_HOME/systemd/user/holdmic.service"
  systemctl --user daemon-reload >/dev/null 2>&1 || true
  rm -f "$CONFIG_HOME/autostart/$APP_ID.desktop"
  rm -f "$BIN_DIR/holdmic" "$DESKTOP_DIR/$APP_ID.desktop" "$ICON_DIR/$APP_ID.svg"
  if command -v omarchy >/dev/null 2>&1; then
    omarchy plugin disable "$PLUGIN_ID" >/dev/null 2>&1 || true
  fi
  rm -rf "$PLUGIN_DIR" "$HOME_DIR/.local/share/holdmic"
  if [ "$PURGE" -eq 1 ]; then
    rm -rf "$CONFIG_HOME/holdmic"
  fi
  say "HoldMic removed."
  exit 0
fi

# ---------------------------------------------------------------- distro
FAMILY=unknown
DISTRO_ID=unknown
DISTRO_NAME="your distribution"
if [ -r /etc/os-release ]; then
  # shellcheck disable=SC1091
  . /etc/os-release
  DISTRO_ID="${ID:-unknown}"
  DISTRO_NAME="${PRETTY_NAME:-${NAME:-$DISTRO_ID}}"
  for candidate in "${ID:-}" ${ID_LIKE:-}; do
    case "$candidate" in
      arch|cachyos|endeavouros|manjaro|garuda) FAMILY=arch; break ;;
      debian|ubuntu|linuxmint|pop|mint|zorin|elementary) FAMILY=deb; break ;;
      fedora|rhel|centos|rocky|almalinux) FAMILY=fedora; break ;;
      opensuse*|suse|sles|tumbleweed) FAMILY=suse; break ;;
    esac
  done
fi

command -v sudo >/dev/null 2>&1 || die "This installer needs sudo to install the GTK, libadwaita and libpulse packages."

say "Installing HoldMic for $(id -un) on $DISTRO_NAME."

# Version floor: GTK 4.12 and libadwaita 1.5.
version_at_least() {
  [ -n "$1" ] || return 1
  printf '%s\n%s\n' "$2" "$1" | sort -V -C
}

too_old() {
  say "This distribution is too old: HoldMic needs GTK 4.12 or newer and libadwaita 1.5 or newer."
  exit 1
}

check_deb_versions() {
  gtk_version=$(apt-cache policy libgtk-4-1 2>/dev/null | sed -n 's/^  Candidate: //p' | head -1)
  adwaita_version=$(apt-cache policy libadwaita-1-0 2>/dev/null | sed -n 's/^  Candidate: //p' | head -1)
  version_at_least "$gtk_version" 4.12 || too_old
  version_at_least "$adwaita_version" 1.5 || too_old
}

if [ "$FAMILY" = deb ]; then
  check_deb_versions
fi

# ---------------------------------------------------------------- packages
install_runtime_packages() {
  case "$FAMILY" in
    arch)
      say "Installing gtk4, libadwaita and libpulse with sudo pacman."
      sudo pacman -Sy --needed --noconfirm --quiet gtk4 libadwaita libpulse >/dev/null
      ;;
    deb)
      say "Installing libgtk-4-1, libadwaita-1-0 and libpulse0 with sudo apt-get."
      sudo apt-get update -qq
      sudo /usr/bin/env DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
        libgtk-4-1 libadwaita-1-0 libpulse0 >/dev/null
      ;;
    fedora)
      say "Installing gtk4, libadwaita and pulseaudio-libs with sudo dnf."
      sudo dnf install -y -q gtk4 libadwaita pulseaudio-libs >/dev/null
      ;;
    suse)
      say "Installing libgtk-4-1, libadwaita-1-0 and libpulse0 with sudo zypper."
      sudo zypper --non-interactive install -y libgtk-4-1 libadwaita-1-0 libpulse0 >/dev/null
      ;;
    *)
      say "Unknown distribution: assuming GTK 4.12+, libadwaita 1.5+ and libpulse are already installed."
      ;;
  esac
}

install_build_packages() {
  case "$FAMILY" in
    arch)
      say "Installing the build tools with sudo pacman."
      sudo pacman -Sy --needed --noconfirm --quiet base-devel gtk4 libadwaita libpulse >/dev/null
      ;;
    deb)
      say "Installing the build tools with sudo apt-get."
      sudo apt-get update -qq
      sudo /usr/bin/env DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
        build-essential pkg-config libgtk-4-dev libadwaita-1-dev libpulse-dev \
        ca-certificates curl git >/dev/null
      ;;
    fedora)
      say "Installing the build tools with sudo dnf."
      sudo dnf install -y -q gcc gcc-c++ make pkgconf-pkg-config gtk4-devel \
        libadwaita-devel pulseaudio-libs-devel ca-certificates curl git >/dev/null
      ;;
    suse)
      say "Installing the build tools with sudo zypper."
      sudo zypper --non-interactive install -y gcc gcc-c++ make pkg-config gtk4-devel \
        libadwaita-devel libpulse-devel ca-certificates curl git >/dev/null
      ;;
    *)
      say "Unknown distribution: install the GTK 4, libadwaita, libpulse development packages and cargo yourself."
      ;;
  esac
}

# ---------------------------------------------------------------- payload
tmp_dir=$(mktemp -d)
trap 'rm -rf "$tmp_dir"' EXIT

payload=""
binary=""
if [ "$FROM_SOURCE" -eq 0 ]; then
  if [ -n "${HOLDMIC_TARBALL:-}" ]; then
    if [ -d "$HOLDMIC_TARBALL" ]; then
      payload="$HOLDMIC_TARBALL"
    else
      [ -f "$HOLDMIC_TARBALL" ] || die "HOLDMIC_TARBALL does not exist: $HOLDMIC_TARBALL"
      mkdir -p "$tmp_dir/extract"
      tar -xzf "$HOLDMIC_TARBALL" -C "$tmp_dir/extract"
      payload="$tmp_dir/extract"
    fi
  elif [ "$(uname -m)" != "x86_64" ] && [ "$(uname -m)" != "amd64" ]; then
    say "No prebuilt binary for $(uname -m); building from source."
    FROM_SOURCE=1
  fi
fi

if [ "$FROM_SOURCE" -eq 1 ]; then
  install_build_packages
  if ! command -v cargo >/dev/null 2>&1; then
    say "Installing rustup and the stable Rust toolchain."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --profile minimal --default-toolchain stable >/dev/null
    # shellcheck disable=SC1091
    . "$HOME_DIR/.cargo/env"
  fi
  say "Cloning and building HoldMic."
  git clone --depth 1 "https://github.com/$GH_OWNER/holdmic.git" "$tmp_dir/src"
  ( cd "$tmp_dir/src" && cargo build --release --locked )
  payload="$tmp_dir/src"
  binary="$tmp_dir/src/target/release/holdmic"
else
  install_runtime_packages
  if [ -z "$payload" ]; then
    base="https://github.com/$GH_OWNER/holdmic/releases/latest/download"
    say "Downloading the release."
    curl -fsSL "$base/holdmic-x86_64-linux.tar.gz" -o "$tmp_dir/holdmic.tar.gz"
    curl -fsSL "$base/SHA256SUMS" -o "$tmp_dir/SHA256SUMS"
    ( cd "$tmp_dir" && grep ' holdmic-x86_64-linux.tar.gz$' SHA256SUMS | sha256sum -c - >/dev/null ) \
      || die "Checksum verification failed."
    mkdir -p "$tmp_dir/extract"
    tar -xzf "$tmp_dir/holdmic.tar.gz" -C "$tmp_dir/extract"
    payload="$tmp_dir/extract"
  fi
  binary="$payload/holdmic"
fi

# The binary must run against this distribution's libraries.
if ! "$binary" --version >/dev/null 2>&1; then
  die "This distribution is too old: HoldMic needs GTK 4.12 or newer, libadwaita 1.5 or newer and libpulse."
fi

# ---------------------------------------------------------------- install
mkdir -p "$BIN_DIR" "$DESKTOP_DIR" "$ICON_DIR"
install -m 755 "$binary" "$BIN_DIR/holdmic"
sed "s|^Exec=holdmic$|Exec=$BIN_DIR/holdmic|" \
  "$payload/data/$APP_ID.desktop" > "$DESKTOP_DIR/$APP_ID.desktop"
install -m 644 "$payload/data/icons/hicolor/scalable/apps/$APP_ID.svg" \
  "$ICON_DIR/$APP_ID.svg"

if [ -d "$payload/omarchy-plugin" ]; then
  mkdir -p "$PLUGIN_SHARE"
  install -m 644 "$payload/omarchy-plugin/manifest.json" \
    "$payload/omarchy-plugin/Panel.qml" "$payload/omarchy-plugin/Service.qml" \
    "$payload/omarchy-plugin/README.md" "$payload/omarchy-plugin/LICENSE" \
    "$PLUGIN_SHARE/"
  if command -v omarchy >/dev/null 2>&1; then
    if ! "$BIN_DIR/holdmic" omarchy-plugin; then
      say "Could not enable the Omarchy bar widget; run 'holdmic omarchy-plugin' later."
    fi
  fi
fi

# ---------------------------------------------------------------- groups
added_groups=()
current_groups=$(id -nG "$(id -un)")
if getent group input >/dev/null 2>&1 \
  && ! printf '%s\n' "$current_groups" | tr ' ' '\n' | grep -qx input; then
  say "Adding $(id -un) to the input group with sudo usermod."
  sudo usermod -aG input "$(id -un)"
  added_groups+=("input")
fi
if getent group openrazer >/dev/null 2>&1 \
  && ! printf '%s\n' "$current_groups" | tr ' ' '\n' | grep -qx openrazer; then
  say "Adding $(id -un) to the openrazer group with sudo usermod."
  sudo usermod -aG openrazer "$(id -un)"
  added_groups+=("openrazer")
fi

case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *) say "$BIN_DIR is not on your PATH; add it to use the holdmic command." ;;
esac

# ---------------------------------------------------------------- start
"$BIN_DIR/holdmic" ctl quit >/dev/null 2>&1 || true
"$BIN_DIR/holdmic" autostart on >/dev/null

if [ -S "$RUNTIME_DIR/systemd/private" ] && command -v systemctl >/dev/null 2>&1; then
  if ! systemctl --user restart holdmic.service >/dev/null 2>&1; then
    nohup "$BIN_DIR/holdmic" --background >/dev/null 2>&1 &
  fi
else
  nohup "$BIN_DIR/holdmic" --background >/dev/null 2>&1 &
fi

say "HoldMic installed. Hold your shortcut to talk."
if [ "${#added_groups[@]}" -gt 0 ]; then
  say "Log out and back in so HoldMic can see your keyboard and mouse."
fi
