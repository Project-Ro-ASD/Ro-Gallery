import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import org.ro.theme as RoTheme

// Izgaranın üstünde yüzen araç çubuğu: Yıllar/Aylar/Günler, yakınlaştırma, İçe Aktar, arama.
Rectangle {
    id: bar

    property var gallery
    readonly property var groupings: [
        { id: "years", text: gallery.tr("top.years") },
        { id: "months", text: gallery.tr("top.months") },
        { id: "days", text: gallery.tr("top.days") }
    ]

    signal uploadRequested()

    implicitWidth: row.implicitWidth + 2 * RoTheme.RoTokens.spaceSm
    implicitHeight: row.implicitHeight + 2 * RoTheme.RoTokens.spaceSm
    radius: RoTheme.RoTokens.radiusLg
    color: Qt.alpha(Kirigami.Theme.backgroundColor, RoTheme.RoTokens.opacityGlassStrong)
    border.width: RoTheme.RoTokens.borderWidth
    border.color: Qt.alpha(Kirigami.Theme.textColor, RoTheme.RoTokens.opacityFrameEdge)

    function sliderToRowHeight(v) { return 110 + Math.round(v * 21 / 10) }
    function rowHeightToSlider(h) { return Math.max(0, Math.min(100, Math.round((h - 110) * 10 / 21))) }

    function clearSearch() { search.text = "" }

    // Yakınlaştırma sürüklenirken düzen en çok ~8 kez hesaplanır.
    Timer {
        id: zoomTimer
        interval: RoTheme.RoTokens.motionFastMs
        onTriggered: bar.gallery.setZoom(bar.sliderToRowHeight(zoom.value))
    }

    Timer {
        id: searchTimer
        interval: RoTheme.RoTokens.motionFastMs
        onTriggered: bar.gallery.setSearch(search.text)
    }

    RowLayout {
        id: row
        anchors.centerIn: parent
        spacing: RoTheme.RoTokens.spaceSm

        QQC2.TabBar {
            id: tabs
            Repeater {
                model: bar.groupings
                QQC2.TabButton {
                    required property var modelData
                    text: modelData.text
                    onClicked: bar.gallery.setGroupingMode(modelData.id)
                }
            }
            Binding {
                target: tabs
                property: "currentIndex"
                value: bar.groupings.findIndex(g => g.id === bar.gallery.grouping)
            }
        }

        RowLayout {
            spacing: 0
            QQC2.ToolButton {
                icon.name: "zoom-out-symbolic"
                QQC2.ToolTip.text: bar.gallery.tr("top.zoomOut")
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
                onClicked: {
                    zoom.value = Math.max(0, zoom.value - 8)
                    zoomTimer.restart()
                }
            }
            QQC2.Slider {
                id: zoom
                from: 0
                to: 100
                stepSize: 1
                implicitWidth: Kirigami.Units.gridUnit * 6
                Component.onCompleted: value = bar.rowHeightToSlider(bar.gallery.rowHeight)
                onMoved: zoomTimer.restart()
            }
            QQC2.ToolButton {
                icon.name: "zoom-in-symbolic"
                QQC2.ToolTip.text: bar.gallery.tr("top.zoomIn")
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
                onClicked: {
                    zoom.value = Math.min(100, zoom.value + 8)
                    zoomTimer.restart()
                }
            }
        }

        QQC2.Button {
            text: bar.gallery.tr("top.import")
            icon.name: "upload-media-symbolic"
            highlighted: true
            onClicked: bar.uploadRequested()
        }

        Kirigami.SearchField {
            id: search
            placeholderText: bar.gallery.tr("top.search")
            implicitWidth: Kirigami.Units.gridUnit * 12
            onTextChanged: searchTimer.restart()
        }

        QQC2.ToolButton {
            icon.name: "window-close-symbolic"
            onClicked: bar.clearSearch()
            QQC2.ToolTip.text: bar.gallery.tr("top.clearSearch")
            QQC2.ToolTip.visible: hovered
            QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
        }
    }
}
