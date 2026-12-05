pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons
import qs.Ui

// HoldMic in the Omarchy bar: the pixel mic glyph and a superwhisper-style
// popup with the live state, shortcuts and the switches that matter.
Panel {
  id: root

  moduleName: "io.github.stov.holdmic"
  ipcTarget: "io.github.stov.holdmic"

  readonly property color accent: Commons.Color.accent
  readonly property color red: Commons.Color.urgent
  readonly property color fg: bar ? bar.foreground : Commons.Color.foreground
  readonly property color dim: Qt.darker(fg, 1.5)
  readonly property string family: bar && bar.fontFamily ? bar.fontFamily : Style.font.family

  readonly property string stateWord: root.micState === "live"
    ? "LIVE"
    : root.micState === "off" ? "PTT OFF" : "MUTED"
  readonly property color stateColor: root.micState === "live"
    ? accent
    : root.micState === "off" ? dim : red

  // The shell creates one service instance per plugin and shares it here.
  readonly property var service: bar && bar.shell
    ? bar.shell.serviceFor("io.github.stov.holdmic") : null
  readonly property string micState: service ? service.micState : "muted"
  readonly property bool pttOn: service ? service.pttOn : true
  readonly property var shortcuts: service ? service.shortcuts : []
  readonly property string microphones: service ? service.microphones : "All"
  readonly property int releaseDelay: service ? service.releaseDelay : 0
  readonly property bool soundCues: service ? service.soundCues : true
  readonly property bool live: service ? service.live : false
  readonly property real level: service ? service.level : 0

  function openSection(section) {
    if (service) service.show(section)
    root.close()
  }

  function togglePtt() {
    if (service) service.toggle()
  }

  function quitHoldMic() {
    if (service) service.quit()
  }

  // Green -> yellow -> red across the meter; unlit red when muted.
  // Same stops as the app: yellow at -18 dBFS (0.75), red at -9 (0.9375).
  function meterColour(t) {
    const green = root.accent
    const red = root.red
    const yellow = Qt.rgba(
      (green.r + red.r) / 2,
      (green.g + red.g) / 2,
      (green.b + red.b) / 2,
      1
    )
    const yellowAt = 0.75
    const redAt = 0.9375
    if (t <= yellowAt) {
      const k = t / yellowAt
      return Qt.rgba(
        green.r + (yellow.r - green.r) * k,
        green.g + (yellow.g - green.g) * k,
        green.b + (yellow.b - green.b) * k,
        1
      )
    }
    if (t <= redAt) {
      const k = (t - yellowAt) / (redAt - yellowAt)
      return Qt.rgba(
        yellow.r + (red.r - yellow.r) * k,
        yellow.g + (red.g - yellow.g) * k,
        yellow.b + (red.b - yellow.b) * k,
        1
      )
    }
    return red
  }

  // 16x14 pixel microphone, the same mark as the window.
  readonly property var micGrid: [
    "......XXXX......",
    ".....XXXXXX.....",
    ".....XXXXXX.....",
    ".....XXXXXX.....",
    ".....XXXXXX.....",
    ".....XXXXXX.....",
    "..X..XXXXXX..X..",
    "..X..XXXXXX..X..",
    "..XX..XXXX..XX..",
    "...XX......XX...",
    "....XXXXXXXX....",
    ".......XX.......",
    ".......XX.......",
    ".....XXXXXX....."
  ]

  Component {
    id: barGlyph

    Item {
      id: glyph
      readonly property real cell: 1.6
      width: 16 * cell
      height: 14 * cell

      Repeater {
        model: 16 * 14

        Rectangle {
          required property int index
          readonly property int column: index % 16
          readonly property int row: Math.floor(index / 16)
          readonly property bool mic: root.micGrid[row].charAt(column) === "X"
          readonly property bool slash: root.micState === "muted"
            && row < 14 && (column === row + 1 || column === row + 2)
          visible: mic || slash
          x: column * glyph.cell
          y: row * glyph.cell
          width: glyph.cell
          height: glyph.cell
          color: slash
            ? root.fg
            : root.micState === "live"
              ? root.accent
              : root.micState === "off"
                ? Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.4)
                : root.red
        }
      }

      // Accent underline while the popup is open.
      Rectangle {
        visible: root.opened
        anchors.bottom: parent.bottom
        width: parent.width
        height: 1
        color: root.accent
      }
    }
  }

  Component {
    id: popupMark

    Item {
      id: mark
      readonly property real cell: 2.2
      width: 16 * cell
      height: 14 * cell

      Repeater {
        model: 16 * 14

        Rectangle {
          required property int index
          readonly property int column: index % 16
          readonly property int row: Math.floor(index / 16)
          readonly property bool mic: root.micGrid[row].charAt(column) === "X"
          readonly property bool slash: root.micState === "muted"
            && row < 14 && (column === row + 1 || column === row + 2)
          visible: mic || slash
          x: column * mark.cell
          y: row * mark.cell
          width: mark.cell
          height: mark.cell
          color: slash
            ? root.fg
            : root.micState === "live"
              ? root.accent
              : root.micState === "off"
                ? Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.4)
                : root.red
        }
      }
    }
  }

  BarIconButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    iconComponent: barGlyph
    active: root.opened
    useActiveColor: false

    onPressed: function(button) {
      if (button === Qt.MiddleButton) root.togglePtt()
      else root.toggle()
    }
  }

  KeyboardPanel {
    id: panel
    anchorItem: button
    owner: root
    bar: root.bar
    open: root.opened
    contentWidth: Style.space(340)
    contentHeight: panel.fittedContentHeight(panel.loadedContentHeight, Style.space(560))

    content: Column {
      id: contentColumn
      width: parent ? parent.width : Style.space(340)
      spacing: Style.space(8)

      // ---- Header: mark, name, state caption, push-to-talk switch ----
      Item {
        width: parent.width
        implicitHeight: Math.max(mark.implicitHeight, labels.implicitHeight, toggle.implicitHeight)

        Loader {
          id: mark
          anchors.left: parent.left
          anchors.verticalCenter: parent.verticalCenter
          sourceComponent: popupMark
        }

        Column {
          id: labels
          anchors.left: mark.right
          anchors.leftMargin: Style.space(12)
          anchors.right: toggle.left
          anchors.rightMargin: Style.space(12)
          anchors.verticalCenter: parent.verticalCenter
          spacing: Style.space(2)

          Text {
            text: "holdmic"
            textFormat: Text.PlainText
            color: root.fg
            font.family: root.family
            font.pixelSize: Style.font.title
            font.bold: true
          }

          Text {
            text: root.stateWord
            textFormat: Text.PlainText
            color: root.stateColor
            font.family: root.family
            font.pixelSize: Style.font.caption
            font.bold: true
            font.letterSpacing: 1.2
          }
        }

        ToggleSwitch {
          id: toggle
          anchors.right: parent.right
          anchors.verticalCenter: parent.verticalCenter
          checked: root.pttOn
          foreground: root.fg
          onToggled: root.togglePtt()
        }
      }

      // ---- Level meter: 16 segments, green -> yellow -> red ----
      Row {
        width: parent.width
        spacing: 2

        Repeater {
          model: 16

          Rectangle {
            required property int index
            readonly property bool lit: root.micState !== "muted"
              && index < Math.round(root.level * 16)
            width: Math.max(2, Math.floor((contentColumn.width - 15 * 2) / 16))
            height: Style.space(4)
            color: lit
              ? root.meterColour(index / 15)
              : Qt.rgba(root.red.r, root.red.g, root.red.b, 0.22)
          }
        }
      }

      PanelSeparator { foreground: root.fg }

      // ---- Shortcuts: one row per bind ----
      Repeater {
        model: root.shortcuts

        PopupRow {
          required property var modelData
          required property int index
          label: index === 0 ? "Shortcut" : "Shortcut " + (index + 1)
          value: modelData.label
          onActivated: root.openSection("shortcuts")
        }
      }

      PopupRow {
        label: "Microphones"
        value: root.microphones
        onActivated: root.openSection("microphones")
      }

      PopupRow {
        label: "Release delay"
        value: root.releaseDelay + " ms"
        onActivated: root.openSection("release-delay")
      }

      PopupRow {
        label: "Sound cues"
        value: root.soundCues ? "On" : "Off"
        onActivated: root.openSection("sound-cues")
      }

      PanelSeparator { foreground: root.fg }

      PopupRow {
        label: "Open HoldMic"
        onActivated: {
          if (root.service) root.service.show()
          root.close()
        }
      }

      PopupRow {
        label: "Quit"
        onActivated: root.quitHoldMic()
      }
    }
  }

  // One label/value row. `value` empty means a plain action row.
  component PopupRow: Item {
    id: row

    property string label: ""
    property string value: ""
    signal activated()

    width: parent ? parent.width : 0
    implicitHeight: Style.spacing.popupRowHeight

    Rectangle {
      anchors.fill: parent
      color: Qt.rgba(root.fg.r, root.fg.g, root.fg.b, hover.containsMouse ? 0.08 : 0)
    }

    Text {
      anchors.left: parent.left
      anchors.verticalCenter: parent.verticalCenter
      text: row.label
      textFormat: Text.PlainText
      color: row.value === "" ? root.fg : root.dim
      font.family: root.family
      font.pixelSize: Style.font.body
    }

    Text {
      anchors.right: parent.right
      anchors.verticalCenter: parent.verticalCenter
      visible: row.value !== ""
      text: row.value + "  ›"
      textFormat: Text.PlainText
      color: root.dim
      font.family: root.family
      font.pixelSize: Style.font.body
      elide: Text.ElideRight
      width: Math.max(0, parent.width - 120)
      horizontalAlignment: Text.AlignRight
    }

    MouseArea {
      id: hover
      anchors.fill: parent
      hoverEnabled: true
      cursorShape: Qt.PointingHandCursor
      onClicked: row.activated()
    }
  }
}
