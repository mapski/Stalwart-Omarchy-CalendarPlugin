pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import qs.Commons
import qs.Ui as Ui
import "Dates.js" as Dates

ColumnLayout {
    id: root
    required property var panel
    readonly property var words: panel.labels
    readonly property var clock: panel.host
    spacing: Style.space(12)
    RowLayout {
        Ink { text:root.words.t("display"); font.pixelSize:typeScale.display; font.bold:true; Layout.fillWidth:true }
        Action { text:root.words.t("done"); bordered:true; onClicked:root.panel.back() }
    }
    Flickable {
        id: scroll
        Layout.fillWidth:true
        Layout.fillHeight:true
        clip:true
        contentHeight:options.implicitHeight
        boundsBehavior:Flickable.StopAtBounds
        Column {
            id: options
            width:scroll.width
            spacing:Style.space(14)
            Grid {
                columns:2
                spacing:Style.space(4)
                Repeater {
                    model:root.clock.formats
                    Action {
                        required property string modelData
                        width:(options.width-Style.space(4))/2
                        text:Dates.literal(root.panel.now.toLocaleString(root.panel.locale,modelData.replace(/ww/g,Dates.week(root.panel.now)))).replace(/\n/g," ")
                        selected:modelData===root.clock.pattern
                        onClicked:root.clock.setFormat(modelData)
                    }
                }
            }
            Flow {
                width:parent.width
                spacing:Style.space(4)
                Repeater {
                    model:["sunday","monday"]
                    Action {
                        required property string modelData
                        required property int index
                        text:root.words.t(modelData)
                        selected:root.panel.weekStart===index
                        onClicked: {
                            root.clock.update({weekStartDay:modelData})
                            Qt.callLater(root.panel.syncIfOpen)
                        }
                    }
                }
                Action {text:root.words.t("timeZone")+" ↗"; onClicked:{root.panel.close();root.clock.bar.run("omarchy-menu-timezone")}}
                Action {
                    property bool autoSync:root.panel.setting("autoRefresh",true)===true
                    text:root.words.t(autoSync?"automatic":"manual")
                    selected:autoSync
                    onClicked:root.clock.update({autoRefresh:!autoSync})
                }
            }
            Flow {
                width:parent.width
                spacing:Style.space(6)
                Ink {text:root.words.t("born");topPadding:Style.space(6)}
                Ui.TextField {
                    id: born
                    width:Style.space(66)
                    text:String(root.panel.setting("birthYear",0)||"")
                    placeholderText:"—"
                    maximumLength:4
                    validator:IntValidator {bottom:1; top:root.panel.now.getFullYear()}
                }
                Ink {text:root.words.t("expectancy");topPadding:Style.space(6)}
                Ui.TextField {
                    id: years
                    width:Style.space(56)
                    text:String(root.panel.setting("lifeExpectancy",80))
                    maximumLength:3
                    validator:IntValidator {bottom:1;top:150}
                }
                Action {
                    text:root.words.t("done")
                    enabled:(!born.text || born.acceptableInput) && years.acceptableInput
                    onClicked:root.clock.update({birthYear:Number(born.text),lifeExpectancy:Number(years.text)})
                }
            }
        }
    }
}
