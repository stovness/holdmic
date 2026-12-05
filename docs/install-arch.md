# Install on Arch

Works on Arch and anything based on it like Omarchy, CachyOS, EndeavourOS and Manjaro.

```sh
curl -fsSL https://raw.githubusercontent.com/stovness/holdmic/main/install.sh | bash
```

It installs `gtk4`, `libadwaita` and `libpulse` with pacman and puts HoldMic in `~/.local/bin`. On Omarchy it also turns on the bar widget.

If this is your first install, log out and back in once afterwards. That lets HoldMic see your keyboard and mouse.

## AUR

HoldMic will be on the AUR as `holdmic` and `holdmic-bin`. AUR sign-ups are paused right now so the packages go up once they open again. Use the command above until then.

## Uninstall

```sh
curl -fsSL https://raw.githubusercontent.com/stovness/holdmic/main/install.sh | bash -s -- --uninstall
```

Your settings stay unless you add `--purge`.

[Back to HoldMic](../README.md)
