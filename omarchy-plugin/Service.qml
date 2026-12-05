import QtQuick
import Quickshell
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons

// Live HoldMic state, read from the app's ctl socket.
//
// The app pushes one JSON line per change, so this keeps a long-running
// `holdmic ctl watch` process and never polls. `--client omarchy` also tells
// the app to hide its own tray icon while this widget is connected.
// Loaded once per shell by the plugin service loader and shared through
// `bar.shell.serviceFor(...)`, so exactly one `holdmic ctl watch` process runs
// no matter how many bar surfaces there are.
Item {
  id: service
  visible: false
  width: 0
  height: 0

  property var shell: null

  property var status: ({})
  property bool pttOn: true
  property bool live: false
  // "live" | "muted" | "off"
  property string micState: "muted"
  property var binds: []
  property var shortcuts: []
  property string microphones: "All microphones"
  property string microphone: "System default"
  property int releaseDelay: 150
  property bool soundCues: true
  property bool connected: false
  // Meter frame from the app: 0..1 across -54..-6 dBFS.
  property real level: 0
  property real peak: 0
  // Another bar instance took over the watch; stay quiet until the shell
  // reloads the plugin.
  property bool superseded: false
  // Restart backoff for the watcher.
  property real startedAt: 0
  property int quickExits: 0

  readonly property color accent: Commons.Color.accent
  readonly property color urgent: Commons.Color.urgent
  readonly property color foreground: Commons.Color.foreground
  readonly property color dim: Qt.darker(Commons.Color.foreground, 1.5)

  signal changed()

  function ingest(line) {
    const text = String(line || "").trim()
    if (text === "" || text.charAt(0) !== "{") return
    let next
    try { next = JSON.parse(text) } catch (e) { return }
    if (!next || typeof next !== "object") return

    // Meter frames arrive between status lines.
    if (next.level !== undefined) {
      level = Number(next.level) || 0
      peak = Number(next.peak) || 0
      changed()
      return
    }

    // The app keeps one watcher per client id and tells the older ones to go.
    if (next.bye !== undefined) {
      superseded = true
      connected = false
      watcher.running = false
      return
    }

    status = next
    connected = true
    quickExits = 0
    pttOn = next.enabled !== false
    live = next.live === true
    micState = !pttOn ? "off" : live ? "live" : "muted"

    const list = Array.isArray(next.binds) ? next.binds : []
    binds = list
    const rows = []
    for (let i = 0; i < list.length; i++) {
      const bind = list[i] || {}
      rows.push({
        label: bind.shortcut || "Shortcut",
        mics: micsLabel(bind.mics)
      })
    }
    shortcuts = rows
    microphones = rows.length > 0 ? rows[0].mics : "All microphones"
    microphone = String(next.source || "System default")
    releaseDelay = Number(next.release_delay_ms || 0)
    soundCues = next.sound_cues !== false
    changed()
  }

  function micsLabel(mics) {
    if (mics === undefined || mics === null || mics === "all") return "All"
    if (Array.isArray(mics)) {
      if (mics.length === 0) return "None"
      if (mics.length === 1) return String(mics[0])
      return mics.length + " microphones"
    }
    return "All"
  }

  function call(args) {
    Quickshell.execDetached(["holdmic", "ctl"].concat(args))
  }

  function toggle() { call(["toggle"]) }
  function show(section) {
    if (section) call(["show", "--section", String(section)])
    else call(["show"])
  }
  function quit() { call(["quit"]) }

  Process {
    id: watcher
    command: ["holdmic", "ctl", "watch", "--client", "omarchy"]
    running: true

    stdout: SplitParser {
      onRead: function(line) { service.ingest(line) }
    }

    onRunningChanged: {
      if (running) {
        service.startedAt = Date.now()
      } else {
        service.connected = false
      }
    }

    // HoldMic restarting closes the socket, which ends the watcher. Back off
    // while it stays down, so a missing app is retried gently.
    // Exit code 3 means another watcher took over: stay stopped.
    onExited: function(exitCode) {
      if (exitCode === 3) {
        service.superseded = true
      }
      if (service.superseded) {
        service.connected = false
        return
      }
      service.quickExits = (Date.now() - service.startedAt < 1000)
        ? service.quickExits + 1 : 0
      restartTimer.interval = Math.min(
        15000,
        1000 * Math.pow(2, Math.max(0, service.quickExits - 1))
      )
      restartTimer.start()
    }
  }

  Timer {
    id: restartTimer
    interval: 1000
    repeat: false
    onTriggered: watcher.running = true
  }
}
