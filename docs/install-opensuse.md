# Install on openSUSE

Works on Tumbleweed.

```sh
curl -fsSL https://raw.githubusercontent.com/stovness/holdmic/main/install.sh | bash
```

It installs `libgtk-4-1`, `libadwaita-1-0` and `libpulse0` with zypper and puts HoldMic in `~/.local/bin`.

If this is your first install, log out and back in once afterwards. That lets HoldMic see your keyboard and mouse.

## Uninstall

```sh
curl -fsSL https://raw.githubusercontent.com/stovness/holdmic/main/install.sh | bash -s -- --uninstall
```

Your settings stay unless you add `--purge`.

[Back to HoldMic](../README.md)
