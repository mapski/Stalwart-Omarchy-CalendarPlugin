import QtQuick
import qs.Commons as Commons
import qs.Ui as Ui

Ui.Button {
    id: control
    readonly property var surface: Commons.Color.popups
    property bool primary: false
    property bool danger: false
    focusable: true
    foreground: primary && !hot && !activeFocus ? Commons.Color.background : danger ? Commons.Color.urgent : control.surface.text
    background: primary ? Commons.Color.accent : "transparent"
    opacity: enabled ? 1 : 0.44
    horizontalPadding: Commons.Style.space(9)
    verticalPadding: Commons.Style.space(6)
}
