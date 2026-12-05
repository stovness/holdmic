# HoldMic bar widget for Omarchy

A bar widget for [HoldMic](../README.md). It shows the mic state and opens a popup with your shortcuts and main settings so you don't need the window.

- **Left click** opens the popup
- **Middle click** toggles push-to-talk
- The icon is red with a slash while muted and turns the theme accent while live
- A small meter fills while the mic is open

Rows in the popup open the matching section of the HoldMic window.

## Install

The HoldMic installer sets this up for you on Omarchy. To add it again later run:

```sh
holdmic omarchy-plugin
```

`holdmic` needs to be on your `PATH` and running. HoldMic hides its own tray icon while the widget is connected so you don't get two.

## Licence

MIT. See [LICENSE](../LICENSE).
