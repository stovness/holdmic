# Install on other distros

Try the installer first. It skips the package step on distros it doesn't know and tells you.

```sh
curl -fsSL https://raw.githubusercontent.com/stovness/holdmic/main/install.sh | bash
```

HoldMic needs GTK 4.12+, libadwaita 1.5+ and libpulse. You also need PulseAudio or PipeWire with `pipewire-pulse`.

## Build from source

The installer can build it for you. This is also what happens on ARM.

```sh
curl -fsSL https://raw.githubusercontent.com/stovness/holdmic/main/install.sh | bash -s -- --from-source
```

Or by hand with Rust and the GTK 4, libadwaita and libpulse dev packages installed:

```sh
git clone https://github.com/stovness/holdmic.git
cd holdmic
cargo build --release
install -Dm755 target/release/holdmic ~/.local/bin/holdmic
holdmic autostart on
```

## Permissions

HoldMic reads your keyboard and mouse directly so your user has to be in the `input` group. Razer gear also needs `openrazer`.

```sh
sudo usermod -aG input "$USER"
```

Log out and back in after. If a device still can't be read the Diagnostics section in the window shows which group it needs.

## Uninstall

```sh
curl -fsSL https://raw.githubusercontent.com/stovness/holdmic/main/install.sh | bash -s -- --uninstall
```

Your settings stay unless you add `--purge`.

[Back to HoldMic](../README.md)
