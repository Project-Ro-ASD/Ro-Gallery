import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import QtQuick.Dialogs
import QtCore
import org.kde.kirigami as Kirigami
import org.ro.theme as RoTheme
import org.roasd.RoGallery

QQC2.ApplicationWindow {
    id: win

    title: backend.tr("app.name")
    visible: true
    width: backend.startWidth
    height: backend.startHeight
    minimumWidth: backend.startFixed ? backend.startWidth : Kirigami.Units.gridUnit * 40
    minimumHeight: backend.startFixed ? backend.startHeight : Kirigami.Units.gridUnit * 28
    maximumWidth: backend.startFixed ? backend.startWidth : 16777215
    maximumHeight: backend.startFixed ? backend.startHeight : 16777215
    color: Kirigami.Theme.backgroundColor

    property bool importAfterFolder: false
    // Tam ekran (görüntüleyicide): kenar çubuğu gizlenir, içerik pencereyi doldurur.
    readonly property bool fullScreen: visibility === Window.FullScreen
    readonly property bool immersive: fullScreen && backend.viewerOpen
    property int visibilityBeforeFullScreen: Window.Windowed

    function toggleFullScreen() {
        if (fullScreen) {
            visibility = visibilityBeforeFullScreen
        } else {
            visibilityBeforeFullScreen = visibility === Window.Maximized ? Window.Maximized : Window.Windowed
            visibility = Window.FullScreen
        }
    }

    Gallery { id: backend }

    Component.onCompleted: {
        if (backend.startGeometry) {
            x = backend.startX
            y = backend.startY
        }
    }
    onClosing: backend.saveWindowRect(x, y, width, height)

    function importPhotos() {
        if (!backend.hasFolders()) {
            importAfterFolder = true
            folderDialog.open()
        } else {
            fileDialog.open()
        }
    }

    FolderDialog {
        id: folderDialog
        title: backend.tr("dialog.chooseFolder")
        currentFolder: StandardPaths.writableLocation(StandardPaths.HomeLocation)
        onAccepted: {
            backend.addFolder(selectedFolder.toString())
            if (win.importAfterFolder && backend.hasFolders())
                fileDialog.open()
            win.importAfterFolder = false
        }
        onRejected: win.importAfterFolder = false
    }

    FileDialog {
        id: fileDialog
        title: backend.tr("dialog.import")
        fileMode: FileDialog.OpenFiles
        currentFolder: StandardPaths.writableLocation(StandardPaths.HomeLocation)
        nameFilters: [backend.tr("dialog.images") + " (*.jpg *.jpeg *.png *.gif *.webp *.bmp *.tif *.tiff *.heic *.heif *.avif *.jxl *.raw *.dng)"]
        onAccepted: backend.importFiles(selectedFiles.map(u => u.toString()))
    }

    // Pencerenin tüm içeriği tek bir kökte durur (ekran görüntüsü bu öğeden alınır).
    Rectangle {
        id: shell
        anchors.fill: parent
        color: Kirigami.Theme.backgroundColor

        Sidebar {
            id: sidebar
            gallery: backend
            visible: !win.immersive
            width: win.immersive ? 0 : Kirigami.Units.gridUnit * 14
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            onAddFolderRequested: folderDialog.open()
            onSettingsRequested: settingsDialog.open()
        }

        // İçerik alanı: ızgara sayfası ya da görüntüleyici.
        Rectangle {
            id: content
            anchors.left: sidebar.right
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            anchors.margins: win.immersive ? 0 : RoTheme.RoTokens.spaceMd
            anchors.leftMargin: 0
            radius: win.immersive ? 0 : RoTheme.RoTokens.radiusMd
            Kirigami.Theme.colorSet: Kirigami.Theme.View
            Kirigami.Theme.inherit: false
            color: Kirigami.Theme.backgroundColor

            Item {
                id: gridPage
                anchors.fill: parent
                visible: !backend.viewerOpen

                PhotoGrid {
                    id: grid
                    anchors.fill: parent
                    gallery: backend
                }

                TopBar {
                    id: topbar
                    gallery: backend
                    anchors.top: parent.top
                    anchors.topMargin: RoTheme.RoTokens.spaceMd
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: Math.min(implicitWidth, parent.width - 2 * RoTheme.RoTokens.spaceMd)
                    height: implicitHeight
                    onUploadRequested: win.importPhotos()
                }

                Kirigami.PlaceholderMessage {
                    anchors.centerIn: parent
                    width: Math.min(parent.width - 2 * RoTheme.RoTokens.spaceXl, Kirigami.Units.gridUnit * 30)
                    visible: backend.emptyVisible
                    text: backend.emptyTitle
                    explanation: backend.emptyText
                    helpfulAction: backend.emptyButton ? addAction : null
                    Kirigami.Action {
                        id: addAction
                        text: backend.tr("empty.addFolder")
                        icon.name: "folder-add-symbolic"
                        onTriggered: folderDialog.open()
                    }
                }

                // Durum hapı: "N fotoğraf · M klasör", tarama ilerlemesi (durdurma düğmesiyle)
                // ya da kısa bir bildirim (içe aktarma sonucu).
                Rectangle {
                    id: status
                    visible: backend.scanning || backend.notice !== "" || backend.totalCount > 0
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.margins: RoTheme.RoTokens.spaceLg
                    implicitWidth: statusRow.implicitWidth + 2 * RoTheme.RoTokens.spaceMd
                    implicitHeight: Math.max(statusRow.implicitHeight, statusLabel.implicitHeight)
                                    + 2 * RoTheme.RoTokens.spaceSm
                    width: implicitWidth
                    height: implicitHeight
                    radius: RoTheme.RoTokens.radiusMd
                    color: Qt.alpha(Kirigami.Theme.backgroundColor, RoTheme.RoTokens.opacityGlassStrong)
                    border.width: RoTheme.RoTokens.borderWidth
                    border.color: Qt.alpha(Kirigami.Theme.textColor, RoTheme.RoTokens.opacityFrameEdge)
                    RowLayout {
                        id: statusRow
                        anchors.centerIn: parent
                        spacing: RoTheme.RoTokens.spaceSm
                        DimLabel {
                            id: statusLabel
                            text: backend.scanning ? backend.scanText
                                  : backend.notice !== "" ? backend.notice
                                  : backend.statusText
                        }
                        QQC2.ToolButton {
                            visible: backend.scanning
                            icon.name: "process-stop-symbolic"
                            display: QQC2.AbstractButton.IconOnly
                            implicitHeight: statusLabel.implicitHeight + RoTheme.RoTokens.spaceSm
                            implicitWidth: implicitHeight
                            onClicked: backend.cancelScan()
                            QQC2.ToolTip.text: backend.tr("scan.stop")
                            QQC2.ToolTip.visible: hovered
                            QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
                        }
                    }
                }

                // Bildirim birkaç saniye sonra kalkar (süren kopyalamanın ilerlemesi kalmaz).
                Timer {
                    id: noticeTimer
                    interval: 5000
                    onTriggered: {
                        if (backend.notice.indexOf("…") < 0)
                            backend.clearNotice()
                    }
                }
                Connections {
                    target: backend
                    function onNoticeChanged() {
                        if (backend.notice !== "")
                            noticeTimer.restart()
                    }
                }
            }

            Loader {
                id: viewerLoader
                anchors.fill: parent
                active: backend.viewerOpen
                onLoaded: item.forceActiveFocus()
                sourceComponent: Viewer {
                    gallery: backend
                    fullScreen: win.fullScreen
                    onFullScreenToggled: win.toggleFullScreen()
                }
            }
        }

    }

    // Kapanınca ızgaraya odak dön (klavye gezintisi için).
    Connections {
        target: backend
        function onViewerOpenChanged() {
            if (!backend.viewerOpen && win.fullScreen)
                win.toggleFullScreen()
            if (!backend.viewerOpen)
                grid.focusGrid()
        }
    }

    // Ayarlar: tanımlanamayan görselleri gösterme anahtarı.
    QQC2.Dialog {
        id: settingsDialog
        parent: QQC2.Overlay.overlay
        anchors.centerIn: parent
        modal: true
        title: backend.tr("settings.title")
        width: Math.min(win.width - 2 * RoTheme.RoTokens.spaceXl, Kirigami.Units.gridUnit * 26)

        ColumnLayout {
            anchors.left: parent.left
            anchors.right: parent.right
            spacing: RoTheme.RoTokens.spaceSm
            QQC2.Switch {
                Layout.fillWidth: true
                text: backend.tr("settings.showUnreadable")
                checked: backend.showUnreadable
                onToggled: backend.setUnreadableVisible(checked)
            }
            DimLabel {
                Layout.fillWidth: true
                text: backend.tr("settings.showUnreadableHint")
                wrapMode: Text.Wrap
            }
        }

        footer: QQC2.DialogButtonBox {
            QQC2.Button {
                text: backend.tr("settings.close")
                icon.name: "dialog-close-symbolic"
                QQC2.DialogButtonBox.buttonRole: QQC2.DialogButtonBox.RejectRole
            }
        }
    }

    // Ölçüm kancası: kitaplık yüklenince bir kez kaydırma turu.
    Timer {
        running: backend.benchScroll && !backend.scanning && backend.photoCount > 0
        interval: 1500
        onTriggered: grid.benchSweep()
    }

    // Sınama yardımcıları: --screenshot / --viewer-shot (pencereyi kaydedip çıkar).
    Timer {
        running: backend.viewerShotPath !== ""
        interval: 1500
        onTriggered: backend.openViewer(0)
    }
    Timer {
        running: backend.shotPath !== "" || backend.viewerShotPath !== ""
        interval: backend.viewerShotPath !== "" ? 4500 : 3500
        onTriggered: {
            const out = backend.viewerShotPath !== "" ? backend.viewerShotPath : backend.shotPath
            shell.grabToImage(result => {
                const saved = result.saveToFile(out)
                console.info("kaydedildi: " + out)
                backend.saveWindowRect(win.x, win.y, win.width, win.height)
                Qt.exit(saved ? 0 : 1)
            })
        }
    }
}
