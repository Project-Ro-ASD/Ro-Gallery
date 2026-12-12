import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.ro.theme as RoTheme

// Izgaradaki tek fotoğraf hücresi. Küçük resim freedesktop önbelleğindeki PNG dosyasıdır;
// kaynak boşsa (henüz hazır değil) yalnızca yer tutucu görünür; "!" ise görsel çözülemedi.
Item {
    id: cell

    property var gallery
    property int photoIndex: -1
    property string thumb: ""
    property real dpr: 1
    property bool isVideo: false
    property bool isLive: false
    property bool isSphere: false
    property string duration: ""
    readonly property bool current: gallery.currentIndex === photoIndex
    readonly property bool hovered: hover.hovered
    readonly property bool failed: thumb === "!"

    signal activated(bool open)
    signal menuRequested()

    Rectangle {
        anchors.fill: parent
        radius: RoTheme.RoTokens.radiusSm
        color: Kirigami.ColorUtils.linearInterpolation(Kirigami.Theme.backgroundColor,
                                                       Kirigami.Theme.textColor,
                                                       RoTheme.RoTokens.opacityMixCard)
    }

    Image {
        anchors.fill: parent
        source: cell.failed ? "" : cell.thumb
        asynchronous: true
        fillMode: Image.PreserveAspectCrop
        sourceSize: Qt.size(cell.width * cell.dpr, cell.height * cell.dpr)
    }

    Kirigami.Icon {
        anchors.centerIn: parent
        visible: cell.failed
        source: "image-missing"
        width: Kirigami.Units.iconSizes.medium
        height: width
        opacity: RoTheme.RoTokens.opacityDisabled
    }

    // Video: sağ altta oynat simgesi ve süre.
    Rectangle {
        visible: cell.isVideo && cell.width > Kirigami.Units.gridUnit * 3
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: RoTheme.RoTokens.spaceSm
        radius: RoTheme.RoTokens.radiusSm
        color: Qt.alpha(Kirigami.Theme.backgroundColor, RoTheme.RoTokens.opacityGlassStrong)
        implicitWidth: badge.implicitWidth + 2 * RoTheme.RoTokens.spaceSm
        implicitHeight: badge.implicitHeight + RoTheme.RoTokens.spaceXs
        width: implicitWidth
        height: implicitHeight
        RowLayout {
            id: badge
            anchors.centerIn: parent
            spacing: RoTheme.RoTokens.spaceXs
            Kirigami.Icon {
                source: "media-playback-start-symbolic"
                Layout.preferredWidth: Kirigami.Units.iconSizes.small
                Layout.preferredHeight: Kirigami.Units.iconSizes.small
            }
            DimLabel {
                visible: cell.duration !== ""
                text: cell.duration
                font.pointSize: Kirigami.Theme.smallFont.pointSize
            }
        }
    }

    // Canlı fotoğraf ve 360°: sol üstte işaret.
    Rectangle {
        visible: (cell.isLive || cell.isSphere) && cell.width > Kirigami.Units.gridUnit * 3
        anchors.left: parent.left
        anchors.top: parent.top
        anchors.margins: RoTheme.RoTokens.spaceSm
        radius: RoTheme.RoTokens.radiusSm
        color: Qt.alpha(Kirigami.Theme.backgroundColor, RoTheme.RoTokens.opacityGlassStrong)
        implicitWidth: marks.implicitWidth + 2 * RoTheme.RoTokens.spaceXs
        implicitHeight: marks.implicitHeight + RoTheme.RoTokens.spaceXs
        width: implicitWidth
        height: implicitHeight
        RowLayout {
            id: marks
            anchors.centerIn: parent
            spacing: RoTheme.RoTokens.spaceXs
            Kirigami.Icon {
                visible: cell.isLive
                source: "view-media-visualization-symbolic"
                Layout.preferredWidth: Kirigami.Units.iconSizes.small
                Layout.preferredHeight: Kirigami.Units.iconSizes.small
            }
            DimLabel {
                visible: cell.isSphere
                text: "360°"
                font.pointSize: Kirigami.Theme.smallFont.pointSize
            }
        }
    }

    CornerMask {
        anchors.fill: parent
        radius: RoTheme.RoTokens.radiusSm
        maskColor: Kirigami.Theme.backgroundColor
    }

    // Üzerine gelme: metin renginin hafif tonu ve ince çerçeve.
    Rectangle {
        anchors.fill: parent
        visible: cell.hovered && !cell.current
        radius: RoTheme.RoTokens.radiusSm
        color: Qt.alpha(Kirigami.Theme.textColor, RoTheme.RoTokens.opacityHover)
        border.width: RoTheme.RoTokens.spaceXs / 2
        border.color: Qt.alpha(Kirigami.Theme.textColor, RoTheme.RoTokens.opacityTaskNormalLine)
    }

    // Geçerli öğe: vurgu rengiyle daha kalın halka.
    Rectangle {
        anchors.fill: parent
        visible: cell.current
        radius: RoTheme.RoTokens.radiusSm
        color: "transparent"
        border.width: RoTheme.RoTokens.spaceXs
        border.color: Kirigami.Theme.highlightColor
    }

    HoverHandler {
        id: hover
        cursorShape: Qt.PointingHandCursor
    }
    // Tek tıklama fotoğrafı açar (seçim klavyeyle de yapılabilir).
    TapHandler {
        onTapped: cell.activated(true)
    }
    TapHandler {
        acceptedButtons: Qt.RightButton
        onTapped: cell.menuRequested()
    }
}
