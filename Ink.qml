import QtQuick
import qs.Commons as Commons

Text {
    readonly property var typeScale: Commons.Style.font
    readonly property var surface: Commons.Color.popups
    textFormat: Text.PlainText
    font.family: typeScale.family
    font.pixelSize: typeScale.body
    color: surface.text
    elide: Text.ElideRight
}
