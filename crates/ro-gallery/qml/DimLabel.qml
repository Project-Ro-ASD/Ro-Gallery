import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// İkincil metin: şemada ForegroundInactive rolü yok; zemin ile metnin %72 karışımı (rehber 01-renkler).
QQC2.Label {
    color: Kirigami.ColorUtils.linearInterpolation(Kirigami.Theme.backgroundColor,
                                                   Kirigami.Theme.textColor, 0.72)
    elide: Text.ElideRight
}
