# HoldMic

Push-to-talk for the whole Linux desktop.

Push-to-talk in Discord and a lot of games only works while that window has focus. Tab out and the key does nothing. HoldMic works outside the app. Your mic stays muted until you hold the key or mouse button, whatever window is in front.

![HoldMic](screenshots/window.png)

- Mutes at the PulseAudio or PipeWire level so every app gets silence
- Any key, mouse button or combo
- Add as many shortcuts as you want and pick which mics each one opens
- Reads input devices directly so focus and the compositor don't matter
- Razer devices on openrazer work too
- Level meter and optional sound cues
- Stays in the tray when closed and starts with your session
- Tiles on tiling window managers and opens as a normal window everywhere else

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/stovness/holdmic/main/install.sh | bash
```

That's it. It sets everything up and starts HoldMic. Run it again to update.

Pick your distro for the details.

[![Arch](https://img.shields.io/badge/Arch-1793D1?style=for-the-badge&logo=archlinux&logoColor=white)](docs/install-arch.md)
[![Ubuntu / Debian](https://img.shields.io/badge/Ubuntu%20%2F%20Debian-E95420?style=for-the-badge&logo=ubuntu&logoColor=white)](docs/install-ubuntu-debian.md)
[![Fedora](https://img.shields.io/badge/Fedora-51A2DA?style=for-the-badge&logo=fedora&logoColor=white)](docs/install-fedora.md)
[![openSUSE](https://img.shields.io/badge/openSUSE-73BA25?style=for-the-badge&logo=opensuse&logoColor=white)](docs/install-opensuse.md)
[![Other](https://img.shields.io/badge/Other-555555?style=for-the-badge&logo=linux&logoColor=white)](docs/install-other.md)

## Omarchy

The installer also adds a bar widget on Omarchy. Click it for quick controls or middle click to toggle.

![Omarchy bar widget](screenshots/omarchy-bar.png)

## Scripting

```sh
holdmic ctl status    # JSON
holdmic ctl watch     # JSON line on every change
holdmic ctl toggle    # also enable and disable
holdmic ctl show
holdmic ctl quit
```

Settings are saved in `~/.config/holdmic/config.toml`.

## License

MIT
