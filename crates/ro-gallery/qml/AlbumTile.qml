import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import org.ro.theme as RoTheme

// Albüm kapağı: kaynak klasörün ilk fotoğrafı, altında klasör adı. Okunabilirlik için alt kısım
// tema zemin rengine doğru solar (sabit siyah degrade yok).
Item {
    id: tile

    property string name
    property string cover: ""
    property real dpr: 1
    property bool active: false

    signal clicked()

    implicitHeight: Kirigami.Units.gridUnit * 4

    Rectangle {
        anchors.fill: parent
        radius: RoTheme.RoTokens.radiusSm
        color: Kirigami.ColorUtils.linearInterpolation(Kirigami.Theme.backgroundColor,
                                                       Kirigami.Theme.textColor,
                                                       RoTheme.RoTokens.opacityMixCard)
    }

    Image {
        anchors.fill: parent
        source: tile.cover
        asynchronous: true
        fillMode: Image.PreserveAspectCrop
        sourceSize: Qt.size(tile.width * tile.dpr, tile.height * tile.dpr)
    }

    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.35; color: Qt.alpha(Kirigami.Theme.backgroundColor, 0) }
            GradientStop { position: 1.0; color: Qt.alpha(Kirigami.Theme.backgroundColor, RoTheme.RoTokens.opacityGlassStrong) }
        }
    }

    CornerMask {
        anchors.fill: parent
        radius: RoTheme.RoTokens.radiusSm
        maskColor: Kirigami.Theme.backgroundColor
    }

    QQC2.Label {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: RoTheme.RoTokens.spaceSm
        text: tile.name
        elide: Text.ElideRight
        font.weight: Font.DemiBold
    }

    Rectangle {
        anchors.fill: parent
        visible: tile.active
        radius: RoTheme.RoTokens.radiusSm
        color: "transparent"
        border.width: RoTheme.RoTokens.spaceXs / 2
        border.color: Kirigami.Theme.highlightColor
    }

    HoverHandler { cursorShape: Qt.PointingHandCursor }
    TapHandler { onTapped: tile.clicked() }
}
