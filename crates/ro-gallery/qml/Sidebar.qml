import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import org.ro.theme as RoTheme

// Sol kenar çubuğu: gezinme, Kaynaklar (klasör ekle/kaldır), Araçlar, albüm kapakları ve Ayarlar.
Item {
    id: side

    property var gallery
    readonly property real dpr: Screen.devicePixelRatio
    readonly property var sources: JSON.parse(gallery.sourcesJson)
    property string activeId: "library"
    property bool albumsVisible: true

    signal addFolderRequested()
    signal settingsRequested()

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
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.bottom: settingsButton.top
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
                text: side.gallery.tr("side.title")
                font.pointSize: Kirigami.Theme.defaultFont.pointSize * 2
                font.weight: Font.Bold
                Layout.leftMargin: RoTheme.RoTokens.spaceSm
                Layout.bottomMargin: RoTheme.RoTokens.spaceMd
            }

            Nav { navId: "library"; kind: "library"; text: side.gallery.tr("nav.library"); icon.name: "view-list-icons-symbolic" }
            Nav { navId: "favorites"; kind: "favorites"; text: side.gallery.tr("nav.favorites"); icon.name: "emblem-favorite-symbolic" }
            Nav { navId: "photos"; kind: "photos"; text: side.gallery.tr("nav.photos"); icon.name: "camera-photo-symbolic" }
            Nav { navId: "videos"; kind: "videos"; text: side.gallery.tr("nav.videos"); icon.name: "camera-video-symbolic" }
            Nav { navId: "deleted"; kind: "deleted"; text: side.gallery.tr("nav.deleted"); icon.name: "user-trash-symbolic" }

            SectionHeader {
                title: side.gallery.tr("side.sources")
                buttonIcon: "list-add"
                buttonTip: side.gallery.tr("side.addFolder")
                onButtonClicked: side.addFolderRequested()
            }

            DimLabel {
                visible: side.sources.length === 0
                Layout.fillWidth: true
                Layout.leftMargin: RoTheme.RoTokens.spaceSm
                text: side.gallery.tr("side.noFolders")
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

            SectionHeader { title: side.gallery.tr("side.utilities") }
            Nav { navId: "util:live"; kind: "util:live"; text: side.gallery.tr("util.live"); icon.name: "view-media-visualization-symbolic" }
            Nav { navId: "util:panoramas"; kind: "util:panoramas"; text: side.gallery.tr("util.panoramas"); icon.name: "view-fullscreen-symbolic" }
            Nav { navId: "util:screenshots"; kind: "util:screenshots"; text: side.gallery.tr("util.screenshots"); icon.name: "view-preview-symbolic" }
            Nav { navId: "util:360"; kind: "util:360"; text: side.gallery.tr("util.360"); icon.name: "object-rotate-right-symbolic" }

            SectionHeader {
                title: side.gallery.tr("side.albums")
                buttonIcon: side.albumsVisible ? "go-up-symbolic" : "go-down-symbolic"
                buttonTip: side.gallery.tr("side.toggleAlbums")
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

    // Ayarlar: kenar çubuğunun dibinde sabit.
    QQC2.ItemDelegate {
        id: settingsButton
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: RoTheme.RoTokens.spaceMd
        text: side.gallery.tr("side.settings")
        icon.name: "configure-symbolic"
        icon.width: Kirigami.Units.iconSizes.small
        icon.height: Kirigami.Units.iconSizes.small
        onClicked: side.settingsRequested()
    }

    QQC2.Menu {
        id: sourceMenu
        property string folder
        function openFor(path) {
            folder = path
            popup()
        }
        QQC2.MenuItem {
            text: side.gallery.tr("side.openFolder")
            icon.name: "document-open-folder-symbolic"
            onTriggered: Qt.openUrlExternally(side.gallery.fileUrl(sourceMenu.folder))
        }
        QQC2.MenuSeparator {}
        QQC2.MenuItem {
            text: side.gallery.tr("side.removeFolder")
            icon.name: "window-close-symbolic"
            onTriggered: side.gallery.removeFolder(sourceMenu.folder)
        }
    }
}
