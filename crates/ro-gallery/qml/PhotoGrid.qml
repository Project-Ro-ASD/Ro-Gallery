import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import org.ro.theme as RoTheme

// Tarihe göre gruplanmış adalet ızgarası. Model (Rust) satır başına bir öğe verir: başlık ya da bir fotoğraf
// satırı. Yalnızca görünen satırların temsilcileri vardır (reuseItems); fotoğraf başına nesne yoktur.
Item {
    id: root

    property var gallery
    readonly property real dpr: Screen.devicePixelRatio

    // Düzen ölçüleri token ve yazı tipi ölçülerinden gelir; hesap Rust'ta yapılır.
    readonly property real marginX: RoTheme.RoTokens.spaceXl
    readonly property real gap: RoTheme.RoTokens.spaceXs
    readonly property real groupGap: RoTheme.RoTokens.spaceLg
    readonly property real headerHeight: titleMetrics.height + subtitleMetrics.height
                                         + RoTheme.RoTokens.spaceXs + RoTheme.RoTokens.spaceLg
    readonly property font titleFont: Qt.font({
        family: Kirigami.Theme.defaultFont.family,
        pointSize: Kirigami.Theme.defaultFont.pointSize * 1.45,
        weight: Font.DemiBold
    })
    readonly property font subtitleFont: Qt.font({
        family: Kirigami.Theme.defaultFont.family,
        pointSize: Kirigami.Theme.defaultFont.pointSize * 0.9
    })

    // Üst çubuğun altında kalmasın diye liste kenarlığı.
    property real topInset: RoTheme.RoTokens.spaceXl

    function focusGrid() { list.forceActiveFocus() }

    // Ölçüm kancası (--bench-scroll): baştan sona ve geri kaydırır, bitince `bench: done` yazar.
    function benchSweep() {
        console.info("bench: start")
        sweep.start()
    }
    SequentialAnimation {
        id: sweep
        NumberAnimation {
            target: list; property: "contentY"; duration: 12000
            from: -list.topMargin; to: list.contentHeight - list.height
        }
        NumberAnimation {
            target: list; property: "contentY"; duration: 12000
            to: -list.topMargin
        }
        ScriptAction { script: console.info("bench: done") }
    }
    // Kesin kaydırma konumu (satırların gerçek yüksekliklerinden): ListView görmediği satırların
    // yüksekliğini tahmin eder ve contentHeight değişkendir; kaydırma çubuğu bu yüzden ona bağlı değil.
    readonly property real exactTotal: gallery.totalHeight + list.topMargin + list.bottomMargin
    function exactTop() {
        if (list.count === 0)
            return 0
        const probe = Math.max(list.contentY, list.originY)
        let idx = list.indexAt(1, probe)
        if (idx < 0)
            idx = list.indexAt(1, probe + list.topMargin)
        const item = idx >= 0 ? list.itemAtIndex(idx) : null
        if (!item)
            return list.contentY + list.topMargin
        return list.topMargin + gallery.rowTop(idx) + (list.contentY - item.y)
    }
    function scrollToExact(top) {
        const target = top - list.topMargin
        if (target <= 0 || list.count === 0) {
            list.positionViewAtBeginning()
            list.contentY = list.originY - list.topMargin + Math.max(0, top)
            return
        }
        const row = gallery.rowAt(target)
        list.positionViewAtIndex(row, ListView.Beginning)
        list.contentY += target - gallery.rowTop(row)
    }

    function openMenu(index) {
        menu.photoIndex = index
        menu.favorite = gallery.isFavoriteAt(index)
        menu.popup()
    }

    FontMetrics { id: titleMetrics; font: root.titleFont }
    FontMetrics { id: subtitleMetrics; font: root.subtitleFont }

    function pushLayout() {
        gallery.configureLayout(list.width, root.dpr, root.gap, root.marginX, root.headerHeight, root.groupGap)
    }
    onHeaderHeightChanged: layoutTimer.restart()

    // Genişlik değişirken (pencere yeniden boyutlanırken) kısa gecikmeyle bir kez hesaplanır.
    Timer {
        id: layoutTimer
        interval: RoTheme.RoTokens.motionFastMs
        onTriggered: root.pushLayout()
    }

    // Görünür satır aralığı (küçük resim önceliği): kaydırma sırasında en çok ~15 Hz.
    Timer {
        id: rangeTimer
        interval: 64
        onTriggered: {
            if (list.count === 0)
                return
            let first = list.indexAt(0, list.contentY + 1)
            let last = list.indexAt(0, list.contentY + list.height - 1)
            if (first < 0) first = 0
            if (last < 0) last = list.count - 1
            root.gallery.setVisibleRange(first, last)
        }
    }

    ListView {
        id: list
        anchors.fill: parent
        model: root.gallery
        clip: true
        reuseItems: true
        cacheBuffer: 0
        topMargin: root.topInset
        bottomMargin: RoTheme.RoTokens.spaceXl
        boundsBehavior: Flickable.StopAtBounds
        focus: true
        activeFocusOnTab: true
        flickDeceleration: 4000
        maximumFlickVelocity: 8000


        onWidthChanged: {
            if (width > 0)
                layoutTimer.restart()
        }
        onContentYChanged: {
            if (!rangeTimer.running)
                rangeTimer.start()
            vbar.follow()
        }
        onHeightChanged: rangeTimer.restart()
        onCountChanged: rangeTimer.restart()
        Component.onCompleted: if (width > 0) root.pushLayout()

        Keys.onPressed: event => {
            event.accepted = root.gallery.keyPressed(event.key)
        }

        delegate: Item {
            id: row

            required property int index
            required property int kind
            required property string label
            required property string subtitle
            required property real rowHeight
            required property real cellHeight
            required property string cells
            required property string thumbs

            readonly property var cellList: kind === 1 ? JSON.parse(cells) : []
            readonly property var thumbList: kind === 1 ? JSON.parse(thumbs) : []

            width: ListView.view.width
            height: rowHeight

            Column {
                visible: row.kind === 0
                x: root.marginX
                spacing: RoTheme.RoTokens.spaceXs
                QQC2.Label {
                    text: row.label
                    font: root.titleFont
                }
                DimLabel {
                    text: row.subtitle
                    font: root.subtitleFont
                }
            }

            Repeater {
                model: row.cellList.length
                PhotoCell {
                    required property int index
                    readonly property var info: row.cellList[index]
                    gallery: root.gallery
                    dpr: root.dpr
                    photoIndex: info ? info.i : -1
                    thumb: row.thumbList[index] ?? ""
                    duration: info && info.d !== undefined ? info.d : ""
                    isVideo: info ? info.d !== undefined : false
                    isLive: info ? info.l === 1 : false
                    isSphere: info ? info.s === 1 : false
                    x: info ? info.x : 0
                    width: info ? info.w : 0
                    height: row.cellHeight
                    onActivated: open => {
                        list.forceActiveFocus()
                        root.gallery.setCurrent(photoIndex)
                        if (open)
                            root.gallery.openViewer(photoIndex)
                    }
                    onMenuRequested: {
                        list.forceActiveFocus()
                        if (root.gallery.currentIndex !== photoIndex)
                            root.gallery.setCurrent(photoIndex)
                        root.openMenu(photoIndex)
                    }
                }
            }
        }
    }

    QQC2.ScrollBar {
        id: vbar
        anchors.top: list.top
        anchors.bottom: list.bottom
        anchors.right: list.right
        orientation: Qt.Vertical
        size: root.exactTotal > 0 ? Math.min(1, list.height / root.exactTotal) : 1
        policy: size < 1 ? QQC2.ScrollBar.AsNeeded : QQC2.ScrollBar.AlwaysOff
        active: hovered || pressed || list.moving
        stepSize: 0.02
        // Liste kaydıkça çubuk izler; kullanıcı çubuğu sürüklerken liste çubuğu izler.
        property bool following: false
        function follow() {
            if (pressed || root.exactTotal <= 0)
                return
            following = true
            position = Math.max(0, Math.min(1 - size, root.exactTop() / root.exactTotal))
            following = false
        }
        onPositionChanged: {
            if (!following)
                root.scrollToExact(position * root.exactTotal)
        }
        Connections {
            target: root.gallery
            function onTotalHeightChanged() { vbar.follow() }
        }
    }

    Connections {
        target: root.gallery
        function onEnsureRowVisible(row) {
            list.positionViewAtIndex(row, ListView.Contain)
        }
        function onRestoreRow(row) {
            list.positionViewAtIndex(row, ListView.Beginning)
        }
        function onScrollToTop() {
            list.positionViewAtBeginning()
            list.contentY = -list.topMargin
        }
    }

    QQC2.Menu {
        id: menu
        property int photoIndex: -1
        property bool favorite: false
        QQC2.MenuItem {
            text: root.gallery.tr("menu.open")
            icon.name: "document-open-symbolic"
            onTriggered: root.gallery.openViewer(menu.photoIndex)
        }
        QQC2.MenuItem {
            text: root.gallery.tr(menu.favorite ? "menu.removeFavorite" : "menu.addFavorite")
            icon.name: "emblem-favorite-symbolic"
            onTriggered: root.gallery.toggleFavoriteAt(menu.photoIndex)
        }
        QQC2.MenuItem {
            text: root.gallery.tr("menu.showFile")
            icon.name: "document-open-folder-symbolic"
            onTriggered: Qt.openUrlExternally(root.gallery.fileUrl(root.gallery.folderOf(menu.photoIndex)))
        }
        QQC2.MenuSeparator {}
        QQC2.MenuItem {
            text: root.gallery.tr(root.gallery.filterKind === "deleted" ? "menu.restore" : "menu.delete")
            icon.name: root.gallery.filterKind === "deleted" ? "edit-undo-symbolic" : "edit-delete-symbolic"
            onTriggered: {
                if (root.gallery.filterKind === "deleted")
                    root.gallery.restoreAt(menu.photoIndex)
                else
                    root.gallery.deleteAt(menu.photoIndex)
            }
        }
    }
}
