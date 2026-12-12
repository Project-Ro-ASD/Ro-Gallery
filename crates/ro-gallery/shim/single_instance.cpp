#include "ro-gallery/shim/single_instance.h"

#include <QDBusConnection>
#include <QDBusConnectionInterface>
#include <QDBusMessage>
#include <QGuiApplication>
#include <QWindow>

namespace ro_gui {

namespace {

const QString kService = QStringLiteral("org.roasd.RoGallery");
const QString kPath = QStringLiteral("/org/roasd/RoGallery");

} // namespace

void InstanceActivator::Activate(const QString& token)
{
    // Wayland'de odak çalma önlemi: ikinci örneğin getirdiği belirteçle etkinleştirme istenir.
    if (!token.isEmpty())
        qputenv("XDG_ACTIVATION_TOKEN", token.toUtf8());
    const auto windows = QGuiApplication::topLevelWindows();
    for (QWindow* w : windows) {
        if (!w->isVisible() && w->visibility() != QWindow::Minimized)
            continue;
        if (w->visibility() == QWindow::Minimized)
            w->showNormal();
        w->raise();
        w->requestActivate();
    }
}

bool claim_single_instance()
{
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.isConnected())
        return true;
    QDBusConnectionInterface* iface = bus.interface();
    if (iface && iface->registerService(kService, QDBusConnectionInterface::DontQueueService,
                                        QDBusConnectionInterface::DontAllowReplacement)
                         .value()
                     == QDBusConnectionInterface::ServiceRegistered) {
        auto* activator = new InstanceActivator(qApp);
        bus.registerObject(kPath, activator, QDBusConnection::ExportAllSlots);
        return true;
    }
    // Başka bir örnek var: onu öne getir.
    QDBusMessage call = QDBusMessage::createMethodCall(kService, kPath, kService, QStringLiteral("Activate"));
    call << QString::fromLocal8Bit(qgetenv("XDG_ACTIVATION_TOKEN"));
    const QDBusMessage reply = bus.call(call, QDBus::Block, 3000);
    // Çağrı yanıtsız kaldıysa (askıda örnek) yine de aç: kullanıcı pencere bekliyor.
    return reply.type() == QDBusMessage::ErrorMessage;
}

} // namespace ro_gui
