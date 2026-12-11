import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Dialogs
import QtCore
import org.kde.kirigami as Kirigami
import org.ro.theme as RoTheme
import org.roasd.RoGallery

QQC2.ApplicationWindow {
    id: win

    title: "Ro-Gallery"
    visible: true
    width: backend.startWidth
    height: backend.startHeight
    minimumWidth: backend.startFixed ? backend.startWidth : Kirigami.Units.gridUnit * 40
    minimumHeight: backend.startFixed ? backend.startHeight : Kirigami.Units.gridUnit * 28
    maximumWidth: backend.startFixed ? backend.startWidth : 16777215
    maximumHeight: backend.startFixed ? backend.startHeight : 16777215
    color: Kirigami.Theme.backgroundColor

    property bool importAfterFolder: false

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
        title: "Taranacak Klasörü Seç"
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
        title: "Fotoğrafları İçe Aktar"
        fileMode: FileDialog.OpenFiles
        currentFolder: StandardPaths.writableLocation(StandardPaths.HomeLocation)
        nameFilters: ["Görseller (*.jpg *.jpeg *.png *.gif *.webp *.bmp *.tif *.tiff *.heic *.heif *.avif *.jxl *.raw *.dng)"]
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
            width: Kirigami.Units.gridUnit * 14
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            onAddFolderRequested: folderDialog.open()
        }

        // İçerik alanı: ızgara sayfası ya da görüntüleyici.
        Rectangle {
            id: content
            anchors.left: sidebar.right
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            anchors.margins: RoTheme.RoTokens.spaceMd
            anchors.leftMargin: 0
            radius: RoTheme.RoTokens.radiusMd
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
                        text: "Klasör Ekle"
                        icon.name: "folder-add-symbolic"
                        onTriggered: folderDialog.open()
                    }
                }

                // Durum hapı: "N fotoğraf · M klasör" ya da tarama ilerlemesi.
                Rectangle {
                    id: status
                    visible: backend.scanning || backend.totalCount > 0
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.margins: RoTheme.RoTokens.spaceLg
                    implicitWidth: statusLabel.implicitWidth + 2 * RoTheme.RoTokens.spaceMd
                    implicitHeight: statusLabel.implicitHeight + 2 * RoTheme.RoTokens.spaceSm
                    width: implicitWidth
                    height: implicitHeight
                    radius: RoTheme.RoTokens.radiusMd
                    color: Qt.alpha(Kirigami.Theme.backgroundColor, RoTheme.RoTokens.opacityGlassStrong)
                    border.width: RoTheme.RoTokens.borderWidth
                    border.color: Qt.alpha(Kirigami.Theme.textColor, RoTheme.RoTokens.opacityFrameEdge)
                    DimLabel {
                        id: statusLabel
                        anchors.centerIn: parent
                        text: backend.scanning
                              ? backend.scanText
                              : backend.photoCount.toLocaleString(Qt.locale(), "f", 0)
                                + " fotoğraf · " + backend.folderCount + " klasör"
                    }
                }
            }

            Loader {
                id: viewerLoader
                anchors.fill: parent
                active: backend.viewerOpen
                onLoaded: item.forceActiveFocus()
                sourceComponent: Viewer { gallery: backend }
            }
        }

    }

    // Kapanınca ızgaraya odak dön (klavye gezintisi için).
    Connections {
        target: backend
        function onViewerOpenChanged() {
            if (!backend.viewerOpen)
                grid.focusGrid()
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
