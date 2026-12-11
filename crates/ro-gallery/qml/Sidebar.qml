import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import org.ro.theme as RoTheme

// Sol kenar çubuğu: gezinme, Sources (klasör ekle/kaldır), Utilities ve albüm kapakları.
Item {
    id: side

    property var gallery
    readonly property real dpr: Screen.devicePixelRatio
    readonly property var sources: JSON.parse(gallery.sourcesJson)
    property string activeId: "library"
    property bool albumsVisible: true

    signal addFolderRequested()

    function select(navId) { activeId = navId }

    // Başlık satırı: bölüm adı ve isteğe bağlı simge düğmesi.
    component SectionHeader: RowLayout {
        property alias title: label.text
        property string buttonIcon: ""
        property string buttonTip: ""
        signal buttonClicked()
        Layout.fillWidth: true
        Layout.topMargin: RoTheme.RoTokens.spaceMd
        DimLabel {
            id: label
            Layout.fillWidth: true
            Layout.leftMargin: RoTheme.RoTokens.spaceSm
            font.weight: Font.DemiBold
        }
        QQC2.ToolButton {
            visible: parent.buttonIcon !== ""
            icon.name: parent.buttonIcon
            display: QQC2.AbstractButton.IconOnly
            onClicked: parent.buttonClicked()
            QQC2.ToolTip.text: parent.buttonTip
            QQC2.ToolTip.visible: hovered
            QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
        }
    }

    component Nav: NavItem {
        Layout.fillWidth: true
        gallery: side.gallery
        active: side.activeId === navId
        onSelected: id => side.select(id)
    }

    Flickable {
        anchors.fill: parent
        contentWidth: width
        contentHeight: column.implicitHeight + RoTheme.RoTokens.spaceXl
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        QQC2.ScrollBar.vertical: QQC2.ScrollBar {}

        ColumnLayout {
            id: column
            x: RoTheme.RoTokens.spaceMd
            width: parent.width - 2 * RoTheme.RoTokens.spaceMd
            y: RoTheme.RoTokens.spaceXl
            spacing: 0

            QQC2.Label {
                text: "Photos"
                font.pointSize: Kirigami.Theme.defaultFont.pointSize * 2
                font.weight: Font.Bold
                Layout.leftMargin: RoTheme.RoTokens.spaceSm
                Layout.bottomMargin: RoTheme.RoTokens.spaceMd
            }

            Nav { navId: "library"; kind: "library"; text: "Library"; icon.name: "view-list-icons-symbolic" }
            Nav { navId: "albums"; kind: "photos"; text: "Albums"; icon.name: "folder-pictures-symbolic" }
            Nav { navId: "favorites"; kind: "favorites"; text: "Favorites"; icon.name: "emblem-favorite-symbolic" }
            Nav { navId: "photos"; kind: "photos"; text: "Photos"; icon.name: "camera-photo-symbolic" }
            Nav { navId: "videos"; kind: "videos"; text: "Videos"; icon.name: "camera-video-symbolic" }
            Nav { navId: "deleted"; kind: "deleted"; text: "Deleted"; icon.name: "user-trash-symbolic" }

            SectionHeader {
                title: "Sources"
                buttonIcon: "list-add"
                buttonTip: "Klasör ekle"
                onButtonClicked: side.addFolderRequested()
            }

            DimLabel {
                visible: side.sources.length === 0
                Layout.fillWidth: true
                Layout.leftMargin: RoTheme.RoTokens.spaceSm
                text: "Henüz klasör eklenmedi"
                wrapMode: Text.Wrap
            }

            Repeater {
                model: side.sources
                Nav {
                    id: src
                    required property var modelData
                    navId: "source:" + modelData.folder
                    kind: "source"
                    value: modelData.folder
                    text: modelData.name
                    icon.name: "folder-symbolic"
                    TapHandler {
                        acceptedButtons: Qt.RightButton
                        onTapped: sourceMenu.openFor(src.modelData.folder)
                    }
                }
            }

            SectionHeader { title: "Utilities" }
            Nav { navId: "util:live"; kind: "util:live"; text: "Live Photos"; icon.name: "view-media-visualization-symbolic" }
            Nav { navId: "util:panoramas"; kind: "util:panoramas"; text: "Panoramas"; icon.name: "view-fullscreen-symbolic" }
            Nav { navId: "util:screenshots"; kind: "util:screenshots"; text: "Screenshots"; icon.name: "view-preview-symbolic" }
            Nav { navId: "util:360"; kind: "util:360"; text: "360°"; icon.name: "object-rotate-right-symbolic" }

            SectionHeader {
                title: "Albums"
                buttonIcon: side.albumsVisible ? "go-up-symbolic" : "go-down-symbolic"
                buttonTip: "Albümleri göster/gizle"
                onButtonClicked: side.albumsVisible = !side.albumsVisible
            }

            Repeater {
                model: side.albumsVisible ? side.sources : []
                AlbumTile {
                    required property var modelData
                    Layout.fillWidth: true
                    Layout.topMargin: RoTheme.RoTokens.spaceSm
                    name: modelData.name
                    cover: modelData.cover
                    dpr: side.dpr
                    active: side.activeId === "album:" + modelData.folder
                    onClicked: {
                        side.gallery.selectFilter("album", modelData.folder)
                        side.select("album:" + modelData.folder)
                    }
                }
            }
        }
    }

    QQC2.Menu {
        id: sourceMenu
        property string folder
        function openFor(path) {
            folder = path
            popup()
        }
        QQC2.MenuItem {
            text: "Klasörü Aç"
            icon.name: "document-open-folder-symbolic"
            onTriggered: Qt.openUrlExternally(side.gallery.fileUrl(sourceMenu.folder))
        }
        QQC2.MenuSeparator {}
        QQC2.MenuItem {
            text: "Kütüphaneden Kaldır"
            icon.name: "window-close-symbolic"
            onTriggered: side.gallery.removeFolder(sourceMenu.folder)
        }
    }
}
