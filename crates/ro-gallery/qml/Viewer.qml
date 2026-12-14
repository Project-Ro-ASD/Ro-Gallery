import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import org.ro.theme as RoTheme
import org.roasd.RoGallery.Player

// Tek fotoğraf ya da video görüntüleyici (video: VideoPlayer.qml). Önce pencere boyutunda (× DPR) çözülür; yalnızca sığdırmanın ötesine
// yakınlaşılınca tam çözünürlük yüklenir. Komşu fotoğraflar önceden çözülür, sayfadan çıkınca bırakılır.
FocusScope {
    id: viewer

    property var gallery
    property bool fullScreen: false
    signal fullScreenToggled()
    readonly property bool video: gallery.viewerVideo
    // 360° öğe (fotoğraf ya da video) oynatıcıda perspektif görünümle gösterilir.
    readonly property bool sphere: gallery.viewerSpherical
    readonly property bool usePlayer: video || sphere
    // Canlı fotoğrafın videosu (düğmeye basınca bir kez oynar).
    property string liveUrl: ""
    function toggleLive() {
        if (liveLoader.active) {
            liveLoader.active = false
            return
        }
        liveUrl = gallery.viewerLiveUrl()
        liveLoader.active = liveUrl !== ""
    }
    readonly property real dpr: Screen.devicePixelRatio
    readonly property bool deletedView: gallery.filterKind === "deleted"

    // Görselin doğal boyutu (yönlendirmesi uygulanmış, cihaz pikseli).
    readonly property real nw: Math.max(1, gallery.viewerWidth)
    readonly property real nh: Math.max(1, gallery.viewerHeight)
    readonly property real fitMargin: RoTheme.RoTokens.spaceXl * 2
    // Düşük çözünürlüklü yükleme kutusu: pencere boyutu × DPR, 256 px adımlarla (yeniden boyutlamada sık yükleme olmasın).
    readonly property size lowSize: Qt.size(Math.ceil(width * dpr / 256) * 256,
                                            Math.ceil(height * dpr / 256) * 256)

    // Yakınlaştırma: 1 = %100 (görsel pikseli başına bir cihaz pikseli).
    property real zoom: 1
    property real panX: 0
    property real panY: 0
    property bool fitted: true
    readonly property real fitZoom: Math.min(1,
        (area.width - 2 * fitMargin) * dpr / nw, (area.height - 2 * fitMargin) * dpr / nh)
    readonly property real lowRatio: low.status === Image.Ready && low.implicitWidth > 0
                                     ? Math.min(1, low.implicitWidth / nw) : 1
    readonly property bool needFull: zoom > lowRatio * 1.02 && lowRatio < 0.999

    // En küçük yakınlaştırma sığdırılmış hâldir: fotoğraf ekranda kaybolacak kadar küçülmez.
    readonly property real minZoom: Math.max(0.01, fitZoom)

    function fit() {
        zoom = minZoom
        panX = 0
        panY = 0
        fitted = true
    }
    // Kaydırma sınırı: büyütülmüş fotoğrafın kenarı ekranın içine girmez; ekrandan küçük
    // eksende fotoğraf ortada kalır.
    function clampPan() {
        const maxX = Math.max(0, (nw * zoom / dpr - area.width) / 2)
        const maxY = Math.max(0, (nh * zoom / dpr - area.height) / 2)
        panX = Math.max(-maxX, Math.min(maxX, panX))
        panY = Math.max(-maxY, Math.min(maxY, panY))
    }
    function actualSize() {
        zoom = 1
        panX = 0
        panY = 0
        fitted = false
    }
    function zoomAt(px, py, factor) {
        const s0 = zoom / dpr
        const ix = (px - (area.width / 2 + panX)) / s0
        const iy = (py - (area.height / 2 + panY)) / s0
        const next = Math.min(16, zoom * factor)
        if (next <= minZoom * 1.001) {
            fit()
            return
        }
        zoom = next
        const s1 = zoom / dpr
        panX = px - ix * s1 - area.width / 2
        panY = py - iy * s1 - area.height / 2
        fitted = false
        clampPan()
    }
    function zoomCenter(factor) { zoomAt(area.width / 2, area.height / 2, factor) }

    // Pencere boyutu değişince sınırlar korunur.
    onFitZoomChanged: {
        if (fitted || zoom < minZoom)
            fit()
        else
            clampPan()
    }
    Connections {
        target: viewer.gallery
        function onViewerUrlChanged() {
            liveLoader.active = false
            viewer.fit()
        }
        function onViewerWidthChanged() { if (viewer.fitted) viewer.fit() }
    }
    Component.onCompleted: {
        fit()
        forceActiveFocus()
    }

    Keys.onPressed: event => {
        const p = playerLoader.item
        if (usePlayer && p) {
            switch (event.key) {
            case Qt.Key_Space: p.mpv.togglePause(); p.wake(); event.accepted = true; return
            case Qt.Key_Left: p.seekBy(event.modifiers & Qt.ShiftModifier ? -30 : -5); event.accepted = true; return
            case Qt.Key_Right: p.seekBy(event.modifiers & Qt.ShiftModifier ? 30 : 5); event.accepted = true; return
            case Qt.Key_Up: p.changeVolume(5); event.accepted = true; return
            case Qt.Key_Down: p.changeVolume(-5); event.accepted = true; return
            case Qt.Key_M: p.mpv.muted = !p.mpv.muted; p.wake(); event.accepted = true; return
            }
        }
        switch (event.key) {
        case Qt.Key_Escape:
            if (fullScreen)
                fullScreenToggled()
            else
                gallery.closeViewer()
            break
        case Qt.Key_F11: fullScreenToggled(); break
        case Qt.Key_L: if (gallery.viewerLive && !usePlayer) toggleLive(); break
        case Qt.Key_PageUp: gallery.navigateViewer(-1); break
        case Qt.Key_PageDown: gallery.navigateViewer(1); break
        case Qt.Key_Left: gallery.navigateViewer(-1); break
        case Qt.Key_Right: gallery.navigateViewer(1); break
        case Qt.Key_Plus:
        case Qt.Key_Equal: zoomCenter(1.25); break
        case Qt.Key_Minus: zoomCenter(0.8); break
        case Qt.Key_F: gallery.viewerToggleFavorite(); break
        case Qt.Key_Delete: gallery.viewerDeleteOrRestore(); break
        default: return
        }
        event.accepted = true
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        RowLayout {
            Layout.fillWidth: true
            Layout.margins: RoTheme.RoTokens.spaceMd
            spacing: RoTheme.RoTokens.spaceMd

            QQC2.Label {
                text: viewer.gallery.viewerName
                font.weight: Font.DemiBold
                elide: Text.ElideMiddle
                Layout.maximumWidth: viewer.width / 2
            }
            DimLabel {
                text: viewer.gallery.viewerMeta
                Layout.fillWidth: true
            }
            QQC2.ToolButton {
                visible: viewer.gallery.viewerLive && !viewer.usePlayer
                icon.name: "view-media-visualization-symbolic"
                text: viewer.gallery.tr("viewer.live")
                checkable: true
                checked: liveLoader.active
                onClicked: viewer.toggleLive()
                QQC2.ToolTip.text: viewer.gallery.tr("viewer.liveTip")
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
            }
            QQC2.ToolButton {
                icon.name: "window-close-symbolic"
                onClicked: viewer.gallery.closeViewer()
                QQC2.ToolTip.text: viewer.gallery.tr("viewer.close")
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.margins: RoTheme.RoTokens.spaceSm
            spacing: RoTheme.RoTokens.spaceSm

            QQC2.RoundButton {
                icon.name: "go-previous-symbolic"
                Layout.alignment: Qt.AlignVCenter
                onClicked: viewer.gallery.navigateViewer(-1)
            }

            Item {
                id: area
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true

                Loader {
                    id: playerLoader
                    anchors.fill: parent
                    // Oynatıcı yalnız video ya da 360° öğe açıkken vardır (mpv fotoğraflarda bellek tutmaz).
                    active: viewer.usePlayer
                    visible: active
                    sourceComponent: VideoPlayer {
                        gallery: viewer.gallery
                        sphere: viewer.sphere
                        still: !viewer.video
                        fullScreen: viewer.fullScreen
                        onFullScreenToggled: viewer.fullScreenToggled()
                    }
                }

                Item {
                    id: stage
                    visible: !viewer.usePlayer
                    width: viewer.nw * viewer.zoom / viewer.dpr
                    height: viewer.nh * viewer.zoom / viewer.dpr
                    x: area.width / 2 + viewer.panX - width / 2
                    y: area.height / 2 + viewer.panY - height / 2

                    // Çözülene kadar önbellekteki küçük resim görünür.
                    Image {
                        anchors.fill: parent
                        source: low.status === Image.Ready ? "" : viewer.gallery.viewerThumb
                        asynchronous: true
                        autoTransform: true
                    }
                    Image {
                        id: low
                        anchors.fill: parent
                        source: viewer.usePlayer ? "" : viewer.gallery.viewerUrl
                        asynchronous: true
                        autoTransform: true
                        fillMode: Image.Stretch
                        sourceSize: viewer.lowSize
                    }
                    Image {
                        id: full
                        anchors.fill: parent
                        source: viewer.needFull && !viewer.usePlayer ? viewer.gallery.viewerUrl : ""
                        asynchronous: true
                        autoTransform: true
                        fillMode: Image.Stretch
                        sourceSize: Qt.size(0, 0)
                        visible: status === Image.Ready
                    }
                    // Canlı fotoğraf: hareketli video fotoğrafın üstünde bir kez oynar, sonra kapanır.
                    Loader {
                        id: liveLoader
                        anchors.fill: parent
                        active: false
                        sourceComponent: MpvItem {
                            source: viewer.liveUrl
                            onEndedChanged: if (ended) liveLoader.active = false
                            onErrorChanged: if (error !== "") liveLoader.active = false
                        }
                    }
                }

                // Komşu fotoğraflar: görünmez ama çözülür; önbellekte hazır beklerler.
                Image {
                    visible: false
                    source: viewer.gallery.viewerPrev
                    asynchronous: true
                    autoTransform: true
                    sourceSize: viewer.lowSize
                }
                Image {
                    visible: false
                    source: viewer.gallery.viewerNext
                    asynchronous: true
                    autoTransform: true
                    sourceSize: viewer.lowSize
                }

                WheelHandler {
                    enabled: !viewer.usePlayer
                    acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                    onWheel: event => viewer.zoomAt(point.position.x, point.position.y,
                                                    Math.pow(1.0016, event.angleDelta.y))
                }
                DragHandler {
                    id: drag
                    enabled: !viewer.usePlayer
                    target: null
                    property point last
                    onActiveChanged: if (active) last = centroid.position
                    onCentroidChanged: {
                        if (!active)
                            return
                        viewer.panX += centroid.position.x - last.x
                        viewer.panY += centroid.position.y - last.y
                        last = centroid.position
                        viewer.clampPan()
                        viewer.fitted = viewer.panX === 0 && viewer.panY === 0
                                        && Math.abs(viewer.zoom - viewer.minZoom) < 0.0001
                    }
                    cursorShape: active ? Qt.ClosedHandCursor : Qt.ArrowCursor
                }
                TapHandler {
                    enabled: !viewer.usePlayer
                    onDoubleTapped: viewer.fitted ? viewer.actualSize() : viewer.fit()
                }
            }

            QQC2.RoundButton {
                icon.name: "go-next-symbolic"
                Layout.alignment: Qt.AlignVCenter
                onClicked: viewer.gallery.navigateViewer(1)
            }
        }
    }

    // Alt araç çubuğu: yüzer, camsı yüzey (video: oynatıcının kendi çubuğu).
    Rectangle {
        visible: !viewer.usePlayer
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: RoTheme.RoTokens.spaceLg
        implicitWidth: tools.implicitWidth + 2 * RoTheme.RoTokens.spaceSm
        implicitHeight: tools.implicitHeight + 2 * RoTheme.RoTokens.spaceSm
        width: implicitWidth
        height: implicitHeight
        radius: RoTheme.RoTokens.radiusLg
        color: Qt.alpha(Kirigami.Theme.backgroundColor, RoTheme.RoTokens.opacityGlassStrong)
        border.width: RoTheme.RoTokens.borderWidth
        border.color: Qt.alpha(Kirigami.Theme.textColor, RoTheme.RoTokens.opacityFrameEdge)

        RowLayout {
            id: tools
            anchors.centerIn: parent
            spacing: RoTheme.RoTokens.spaceXs

            QQC2.ToolButton {
                icon.name: "zoom-out-symbolic"
                onClicked: viewer.zoomCenter(0.8)
            }
            QQC2.Label {
                text: Math.round(viewer.zoom * 100) + "%"
                horizontalAlignment: Text.AlignHCenter
                Layout.minimumWidth: Kirigami.Units.gridUnit * 3
            }
            QQC2.ToolButton {
                icon.name: "zoom-in-symbolic"
                onClicked: viewer.zoomCenter(1.25)
            }
            QQC2.Button {
                text: viewer.gallery.tr("viewer.fit")
                flat: true
                onClicked: viewer.fit()
            }
            QQC2.ToolButton {
                icon.name: viewer.gallery.viewerFavorite ? "starred-symbolic" : "non-starred-symbolic"
                icon.color: viewer.gallery.viewerFavorite ? Kirigami.Theme.highlightColor
                                                          : Kirigami.Theme.textColor
                onClicked: viewer.gallery.viewerToggleFavorite()
                QQC2.ToolTip.text: viewer.gallery.tr(viewer.gallery.viewerFavorite ? "viewer.removeFavorite"
                                                                                   : "viewer.addFavorite")
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
            }
            QQC2.Button {
                text: viewer.gallery.tr(viewer.deletedView ? "menu.restore" : "menu.delete")
                icon.name: viewer.deletedView ? "edit-undo-symbolic" : "edit-delete-symbolic"
                flat: true
                onClicked: viewer.gallery.viewerDeleteOrRestore()
                QQC2.ToolTip.text: viewer.gallery.tr(viewer.deletedView ? "viewer.restoreTip" : "viewer.deleteTip")
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
            }
        }
    }
}
