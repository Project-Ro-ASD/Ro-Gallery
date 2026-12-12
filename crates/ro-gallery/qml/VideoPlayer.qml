import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import QtQuick.Dialogs
import QtCore
import org.kde.kirigami as Kirigami
import org.ro.theme as RoTheme
import org.roasd.RoGallery.Player

// Video oynatıcı: mpv görüntüsü ve kendiliğinden gizlenen, Ro temalı denetim çubuğu. 360° fotoğraf
// ve videolar da burada gösterilir (sürükleyerek bakılır); fotoğrafta (still) zaman denetimleri yoktur.
// Kontroller hazır QQC2/Kirigami bileşenleridir (Ro-Style çizer); yüzey üst çubuktaki camsı haptır.
Item {
    id: player

    property var gallery
    property bool fullScreen: false
    // 360° (eşdörtgen) kaynak ve hareketsiz görsel (360° fotoğraf).
    property bool sphere: false
    property bool still: false
    signal fullScreenToggled()

    readonly property alias mpv: mpv
    // Çözücüsü olmayan video mpv'ye verilmez (yalnız sesi çalar, görüntü siyah kalırdı).
    readonly property string missingCodec: gallery.viewerMissingCodec
    readonly property var subTracks: mpv.tracks.filter(t => t.type === "sub")
    readonly property var audioTracks: mpv.tracks.filter(t => t.type === "audio")
    readonly property bool menuOpen: subMenu.opened || audioMenu.opened || speedMenu.opened
    // Oynarken fare durunca çubuk gizlenir; duraklatılmış, bitmiş ya da menü açıkken görünür kalır.
    property bool awake: true
    readonly property bool controlsShown: awake || mpv.paused || mpv.ended || !mpv.loaded
                                          || menuOpen || barHover.hovered

    function wake() {
        awake = true
        idle.restart()
    }
    function clock(seconds) {
        const s = Math.max(0, Math.round(seconds))
        const h = Math.floor(s / 3600)
        const m = Math.floor(s / 60) % 60
        const ss = String(s % 60).padStart(2, "0")
        return h > 0 ? h + ":" + String(m).padStart(2, "0") + ":" + ss : m + ":" + ss
    }
    function trackName(t) {
        const parts = []
        if (t.title)
            parts.push(t.title)
        if (t.lang)
            parts.push(t.lang)
        return parts.length > 0 ? parts.join(" · ") : gallery.tr("player.track").arg(t.id)
    }
    function changeVolume(delta) {
        mpv.muted = false
        mpv.volume = Math.max(0, Math.min(100, mpv.volume + delta))
        wake()
    }
    function placeSubtitles() {
        mpv.setSubtitleMargin(controlsShown && mpv.error === ""
                              ? bar.height + 2 * RoTheme.RoTokens.spaceLg : 0)
    }
    onControlsShownChanged: placeSubtitles()
    onHeightChanged: placeSubtitles()

    function seekBy(seconds) {
        mpv.seek(seconds, true)
        wake()
    }

    Timer {
        id: idle
        interval: 2500
        running: true
        onTriggered: player.awake = false
    }

    // Ses düzeyi ve sessiz videolar arasında ve oturumlar arasında korunur (ro-gallery.ini, [player]).
    Settings {
        id: store
        location: player.gallery.settingsUrl
        category: "player"
        property int volume: 100
        property bool muted: false
    }
    Component.onCompleted: {
        mpv.volume = store.volume
        mpv.muted = store.muted
    }
    Connections {
        target: mpv
        function onVolumeChanged() { store.volume = mpv.volume }
        function onMutedChanged() { store.muted = mpv.muted }
    }

    MpvItem {
        id: mpv
        anchors.fill: parent
        sphere: player.sphere
        source: player.missingCodec === "" ? player.gallery.viewerUrl : ""
        subtitleFont: Kirigami.Theme.defaultFont.family
        mediaTitle: player.gallery.viewerName
        artUrl: player.gallery.viewerThumb
        onNextRequested: player.gallery.navigateViewer(1)
        onPreviousRequested: player.gallery.navigateViewer(-1)
        onLoadedChanged: player.placeSubtitles()
    }

    // Açılana kadar küçük resim görünür.
    Image {
        anchors.fill: parent
        visible: !mpv.loaded && mpv.error === "" && player.missingCodec === ""
        source: player.gallery.viewerThumb
        fillMode: Image.PreserveAspectFit
        asynchronous: true
    }

    Kirigami.PlaceholderMessage {
        anchors.centerIn: parent
        width: Math.min(parent.width - 2 * RoTheme.RoTokens.spaceXl, Kirigami.Units.gridUnit * 28)
        visible: mpv.error !== "" || player.missingCodec !== ""
        icon.name: "video-x-generic"
        text: player.missingCodec !== ""
              ? player.gallery.tr("player.missingCodec").arg(player.missingCodec)
              : player.gallery.tr("player.cannotPlay")
        explanation: player.gallery.tr(player.missingCodec !== "" ? "player.missingCodecHint"
                                                                  : "player.codecHint")
    }

    HoverHandler {
        id: hover
        onPointChanged: player.wake()
        cursorShape: player.controlsShown || !player.fullScreen ? Qt.ArrowCursor : Qt.BlankCursor
    }
    TapHandler {
        onTapped: {
            if (!player.still)
                mpv.togglePause()
            player.wake()
        }
        onDoubleTapped: player.fullScreenToggled()
    }

    // 360°: sürükleyerek etrafa bakılır, tekerlekle yakınlaştırılır.
    DragHandler {
        enabled: player.sphere
        target: null
        property point last
        onActiveChanged: if (active) last = centroid.position
        onCentroidChanged: {
            if (!active)
                return
            const k = 100 / Math.max(1, player.width)
            mpv.look(-(centroid.position.x - last.x) * k, (centroid.position.y - last.y) * k)
            last = centroid.position
            player.wake()
        }
        cursorShape: active ? Qt.ClosedHandCursor : Qt.OpenHandCursor
    }
    WheelHandler {
        enabled: player.sphere
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: event => mpv.zoomView(Math.pow(1.0016, event.angleDelta.y))
    }
    QQC2.Label {
        visible: player.sphere && mpv.loaded && player.controlsShown
        anchors.top: parent.top
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.topMargin: RoTheme.RoTokens.spaceLg
        padding: RoTheme.RoTokens.spaceSm
        text: player.gallery.tr("player.sphereHint")
        background: Rectangle {
            radius: RoTheme.RoTokens.radiusMd
            color: Qt.alpha(Kirigami.Theme.backgroundColor, RoTheme.RoTokens.opacityGlassStrong)
        }
    }

    // Denetim çubuğu.
    Rectangle {
        id: bar
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: RoTheme.RoTokens.spaceLg
        // Hareketsiz görselde (360° fotoğraf) yalnız birkaç düğme var: çubuk içeriği kadar.
        width: player.still ? barColumn.implicitWidth + 2 * RoTheme.RoTokens.spaceSm
                            : Math.min(parent.width - 2 * RoTheme.RoTokens.spaceLg, Kirigami.Units.gridUnit * 46)
        implicitHeight: barColumn.implicitHeight + 2 * RoTheme.RoTokens.spaceSm
        height: implicitHeight
        radius: RoTheme.RoTokens.radiusLg
        color: Qt.alpha(Kirigami.Theme.backgroundColor, RoTheme.RoTokens.opacityGlassStrong)
        border.width: RoTheme.RoTokens.borderWidth
        border.color: Qt.alpha(Kirigami.Theme.textColor, RoTheme.RoTokens.opacityFrameEdge)
        opacity: player.controlsShown ? 1 : 0
        visible: opacity > 0 && mpv.error === "" && player.missingCodec === ""
        Behavior on opacity {
            NumberAnimation { duration: RoTheme.RoTokens.motionFastMs; easing.type: Easing.OutCubic }
        }

        HoverHandler { id: barHover }

        ColumnLayout {
            id: barColumn
            anchors.fill: parent
            anchors.margins: RoTheme.RoTokens.spaceSm
            spacing: 0

            RowLayout {
                Layout.fillWidth: true
                visible: !player.still
                spacing: RoTheme.RoTokens.spaceSm
                DimLabel {
                    text: player.clock(seekBar.pressed ? seekBar.value : mpv.position)
                    font.features: { "tnum": 1 }
                }
                QQC2.Slider {
                    id: seekBar
                    Layout.fillWidth: true
                    from: 0
                    to: Math.max(mpv.duration, 0.001)
                    enabled: mpv.loaded && mpv.duration > 0
                    Binding on value {
                        when: !seekBar.pressed
                        value: mpv.position
                    }
                    onMoved: mpv.seek(value)
                }
                DimLabel {
                    text: player.clock(mpv.duration)
                    font.features: { "tnum": 1 }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: RoTheme.RoTokens.spaceXs

                QQC2.ToolButton {
                    visible: !player.still
                    icon.name: mpv.paused || mpv.ended ? "media-playback-start-symbolic"
                                                       : "media-playback-pause-symbolic"
                    display: QQC2.AbstractButton.IconOnly
                    text: player.gallery.tr(mpv.paused || mpv.ended ? "player.play" : "player.pause")
                    onClicked: mpv.togglePause()
                    QQC2.ToolTip.text: text
                    QQC2.ToolTip.visible: hovered
                    QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
                }
                QQC2.ToolButton {
                    visible: !player.still
                    icon.name: "media-seek-backward-symbolic"
                    display: QQC2.AbstractButton.IconOnly
                    text: player.gallery.tr("player.back")
                    onClicked: player.seekBy(-10)
                    QQC2.ToolTip.text: text
                    QQC2.ToolTip.visible: hovered
                    QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
                }
                QQC2.ToolButton {
                    visible: !player.still
                    icon.name: "media-seek-forward-symbolic"
                    display: QQC2.AbstractButton.IconOnly
                    text: player.gallery.tr("player.forward")
                    onClicked: player.seekBy(10)
                    QQC2.ToolTip.text: text
                    QQC2.ToolTip.visible: hovered
                    QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
                }

                QQC2.ToolButton {
                    visible: !player.still
                    icon.name: mpv.muted || mpv.volume === 0 ? "audio-volume-muted-symbolic"
                             : mpv.volume < 50 ? "audio-volume-low-symbolic" : "audio-volume-high-symbolic"
                    display: QQC2.AbstractButton.IconOnly
                    text: player.gallery.tr(mpv.muted ? "player.unmute" : "player.mute")
                    onClicked: mpv.muted = !mpv.muted
                    QQC2.ToolTip.text: text
                    QQC2.ToolTip.visible: hovered
                    QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
                }
                QQC2.Slider {
                    id: volumeSlider
                    visible: !player.still
                    implicitWidth: Kirigami.Units.gridUnit * 5
                    from: 0
                    to: 100
                    stepSize: 1
                    Binding on value {
                        when: !volumeSlider.pressed
                        value: mpv.muted ? 0 : mpv.volume
                    }
                    onMoved: {
                        mpv.muted = false
                        mpv.volume = value
                    }
                }

                Item { Layout.fillWidth: true }

                QQC2.ToolButton {
                    visible: !player.still
                    icon.name: "media-view-subtitles-symbolic"
                    display: QQC2.AbstractButton.IconOnly
                    text: player.gallery.tr("player.subtitles")
                    checked: mpv.subtitleId > 0
                    onClicked: subMenu.popup(this, 0, -subMenu.implicitHeight)
                    QQC2.ToolTip.text: text
                    QQC2.ToolTip.visible: hovered && !subMenu.opened
                    QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
                }
                QQC2.ToolButton {
                    visible: player.audioTracks.length > 1 && !player.still
                    icon.name: "audio-x-generic-symbolic"
                    display: QQC2.AbstractButton.IconOnly
                    text: player.gallery.tr("player.audio")
                    onClicked: audioMenu.popup(this, 0, -audioMenu.implicitHeight)
                    QQC2.ToolTip.text: text
                    QQC2.ToolTip.visible: hovered && !audioMenu.opened
                    QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
                }
                QQC2.ToolButton {
                    visible: !player.still
                    text: mpv.speed.toLocaleString(Qt.locale(), "f", mpv.speed % 1 === 0 ? 0 : 2) + "×"
                    onClicked: speedMenu.popup(this, 0, -speedMenu.implicitHeight)
                    QQC2.ToolTip.text: player.gallery.tr("player.speed")
                    QQC2.ToolTip.visible: hovered && !speedMenu.opened
                    QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
                }
                QQC2.ToolButton {
                    icon.name: player.gallery.viewerFavorite ? "starred-symbolic" : "non-starred-symbolic"
                    icon.color: player.gallery.viewerFavorite ? Kirigami.Theme.highlightColor
                                                              : Kirigami.Theme.textColor
                    display: QQC2.AbstractButton.IconOnly
                    text: player.gallery.tr(player.gallery.viewerFavorite ? "viewer.removeFavorite"
                                                                          : "viewer.addFavorite")
                    onClicked: player.gallery.viewerToggleFavorite()
                    QQC2.ToolTip.text: text
                    QQC2.ToolTip.visible: hovered
                    QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
                }
                QQC2.ToolButton {
                    readonly property bool deleted: player.gallery.filterKind === "deleted"
                    icon.name: deleted ? "edit-undo-symbolic" : "edit-delete-symbolic"
                    display: QQC2.AbstractButton.IconOnly
                    text: player.gallery.tr(deleted ? "viewer.restoreTip" : "viewer.deleteTip")
                    onClicked: player.gallery.viewerDeleteOrRestore()
                    QQC2.ToolTip.text: text
                    QQC2.ToolTip.visible: hovered
                    QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
                }
                QQC2.ToolButton {
                    icon.name: player.fullScreen ? "view-restore-symbolic" : "view-fullscreen-symbolic"
                    display: QQC2.AbstractButton.IconOnly
                    text: player.gallery.tr(player.fullScreen ? "player.exitFullscreen" : "player.fullscreen")
                    onClicked: player.fullScreenToggled()
                    QQC2.ToolTip.text: text
                    QQC2.ToolTip.visible: hovered
                    QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
                }
            }
        }
    }

    QQC2.Menu {
        id: subMenu
        QQC2.MenuItem {
            text: player.gallery.tr("player.subtitlesOff")
            checkable: true
            checked: mpv.subtitleId === 0
            onTriggered: mpv.subtitleId = 0
        }
        Instantiator {
            model: player.subTracks
            delegate: QQC2.MenuItem {
                required property var modelData
                text: player.trackName(modelData)
                checkable: true
                checked: mpv.subtitleId === modelData.id
                onTriggered: mpv.subtitleId = modelData.id
            }
            onObjectAdded: (index, object) => subMenu.insertItem(index + 1, object)
            onObjectRemoved: (index, object) => subMenu.removeItem(object)
        }
        QQC2.MenuSeparator {}
        QQC2.MenuItem {
            text: player.gallery.tr("player.addSubtitle")
            icon.name: "document-open-symbolic"
            onTriggered: subtitleDialog.open()
        }
    }

    QQC2.Menu {
        id: audioMenu
        Instantiator {
            model: player.audioTracks
            delegate: QQC2.MenuItem {
                required property var modelData
                text: player.trackName(modelData)
                checkable: true
                checked: mpv.audioId === modelData.id
                onTriggered: mpv.audioId = modelData.id
            }
            onObjectAdded: (index, object) => audioMenu.insertItem(index, object)
            onObjectRemoved: (index, object) => audioMenu.removeItem(object)
        }
    }

    QQC2.Menu {
        id: speedMenu
        Instantiator {
            model: [0.5, 0.75, 1, 1.25, 1.5, 2]
            delegate: QQC2.MenuItem {
                required property real modelData
                text: modelData.toLocaleString(Qt.locale(), "f", modelData % 1 === 0 ? 0 : 2) + "×"
                checkable: true
                checked: Math.abs(mpv.speed - modelData) < 0.001
                onTriggered: mpv.speed = modelData
            }
            onObjectAdded: (index, object) => speedMenu.insertItem(index, object)
            onObjectRemoved: (index, object) => speedMenu.removeItem(object)
        }
    }

    FileDialog {
        id: subtitleDialog
        title: player.gallery.tr("dialog.subtitle")
        fileMode: FileDialog.OpenFile
        currentFolder: {
            const url = player.gallery.viewerUrl
            return url.substring(0, url.lastIndexOf("/"))
        }
        nameFilters: [player.gallery.tr("dialog.subtitles")
                      + " (*.srt *.ass *.ssa *.vtt *.sub *.idx *.sup *.smi *.txt)"]
        onAccepted: mpv.addSubtitle(selectedFile.toString())
    }
}
