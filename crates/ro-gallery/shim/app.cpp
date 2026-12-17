#include "ro-gallery/shim/app.h"
#include "ro-gallery/shim/mpv_item.h"
#include "ro-gallery/shim/single_instance.h"

#include <malloc.h>

#include <QGuiApplication>
#include <QIcon>
#include <QQuickStyle>
#include <QQuickWindow>
#include <QSGRendererInterface>
#include <QString>

namespace ro_gui {

AppHost::AppHost(const rust::Vec<rust::String>& args, rust::Str version, rust::Str display_name, bool unique)
{
    for (const rust::String& a : args)
        storage_.emplace_back(a.data(), qsizetype(a.size()));
    for (QByteArray& a : storage_)
        argv_.push_back(a.data());
    argv_.push_back(nullptr);
    argc_ = int(storage_.size());

    // Küçük resim işçileri çok iş parçacıklı çalışır; iş parçacığı başına ayrı yığın (arena) açılmasın,
    // boştaki bellek şişmesin. İş parçacıkları başlamadan önce ayarlanır.
    mallopt(M_ARENA_MAX, 2);

    // Oynatıcı mpv'nin OpenGL çizim arayüzünü kullanır; sahne grafiği OpenGL olmalı (Linux'ta zaten
    // varsayılandır, ortam değişkeniyle Vulkan seçilmiş olsa bile).
    QQuickWindow::setGraphicsApi(QSGRendererInterface::OpenGL);
    app_ = std::make_unique<QApplication>(argc_, argv_.data());
    register_player_types();
    // Quick kontrolleri Ro-Style'ın çizdiği KDE masaüstü stilinden gelir (kullanıcı ayarı ezilmez).
    if (qEnvironmentVariableIsEmpty("QT_QUICK_CONTROLS_STYLE"))
        QQuickStyle::setStyle(QStringLiteral("org.kde.desktop"));

    QApplication::setApplicationName(QStringLiteral("ro-gallery"));
    // Görünen ad sistem diline göredir (Galeri / Gallery); kimlik ve ayar yolu "ro-gallery" kalır.
    QApplication::setApplicationDisplayName(QString::fromUtf8(display_name.data(), qsizetype(display_name.size())));
    QApplication::setApplicationVersion(QString::fromUtf8(version.data(), qsizetype(version.size())));
    QApplication::setOrganizationName(QStringLiteral("Ro-ASD"));
    QApplication::setDesktopFileName(QStringLiteral("ro-gallery"));
    QApplication::setWindowIcon(QIcon::fromTheme(QStringLiteral("ro-gallery")));

    if (unique)
        secondary_ = !claim_single_instance();
}

AppHost::~AppHost() = default;

std::int32_t AppHost::exec()
{
    return QApplication::exec();
}

std::unique_ptr<AppHost> create_app(const rust::Vec<rust::String>& args, rust::Str version, rust::Str display_name,
                                    bool unique)
{
    return std::make_unique<AppHost>(args, version, display_name, unique);
}

void trim_memory()
{
    malloc_trim(0);
}

} // namespace ro_gui
