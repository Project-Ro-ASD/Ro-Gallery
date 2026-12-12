#pragma once
// Tek örnek: Ro-Gallery ikinci kez başlatılırsa yeni pencere açılmaz, çalışan pencere öne gelir.
// Böylece iki süreç aynı ro-gallery.ini dosyasına birbirinin değişikliklerini ezerek yazmaz.
// Oturum veri yolu yoksa (konteyner, CI) her örnek bağımsız çalışır.

#include <QString>
#include <QObject>

namespace ro_gui {

class InstanceActivator : public QObject
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.roasd.RoGallery")
public:
    using QObject::QObject;

public Q_SLOTS:
    // İkinci örnek çağırır; `token` Wayland etkinleştirme belirtecidir (XDG_ACTIVATION_TOKEN).
    void Activate(const QString& token);
};

// `true`: bu süreç tek örnek (ya da veri yolu yok) ve çalışmalı. `false`: başka bir örnek zaten
// çalışıyor ve öne getirildi; bu süreç hemen çıkmalı.
bool claim_single_instance();

} // namespace ro_gui
