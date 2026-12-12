import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Kenar çubuğundaki gezinme satırı (hazır ItemDelegate; görünümü stil çizer).
QQC2.ItemDelegate {
    id: item

    property var gallery
    property string navId
    property string kind
    property string value: ""
    property bool active: false

    signal selected(string navId)

    highlighted: active
    icon.width: Kirigami.Units.iconSizes.small
    icon.height: Kirigami.Units.iconSizes.small
    onClicked: {
        gallery.selectFilter(kind, value)
        selected(navId)
    }
}
