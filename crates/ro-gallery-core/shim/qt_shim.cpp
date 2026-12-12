#include "ro-gallery-core/shim/qt_shim.h"
#include "ro-gallery-core/src/qt.rs.h"

#include <QCoreApplication>
#include <QImageIOHandler>
#include <QRect>
#include <QImageReader>
#include <QSettings>
#include <QSize>
#include <QString>
#include <QStringList>
#include <QVariant>

namespace ro {

namespace {

QString toQString(rust::Str s)
{
    return QString::fromUtf8(s.data(), qsizetype(s.size()));
}

rust::String fromQString(const QString& s)
{
    const QByteArray u = s.toUtf8();
    return rust::String(u.constData(), size_t(u.size()));
}

rust::Vec<rust::String> fromList(const QStringList& list)
{
    rust::Vec<rust::String> out;
    for (const QString& s : list)
        out.push_back(fromQString(s));
    return out;
}

QStringList toList(const rust::Vec<rust::String>& v)
{
    QStringList out;
    for (const rust::String& s : v)
        out.append(QString::fromUtf8(s.data(), qsizetype(s.size())));
    return out;
}

} // namespace

void init_qt()
{
    static int argc = 1;
    static char name[] = "ro-gallery";
    static char* argv[] = {name, nullptr};
    // Süreç boyunca yaşar; bilerek silinmez.
    static QCoreApplication* app = new QCoreApplication(argc, argv);
    (void)app;
}

SettingsData read_settings(rust::Str path)
{
    QSettings s(toQString(path), QSettings::IniFormat);
    QStringList folders = s.value(QStringLiteral("library/folders")).toStringList();
    folders.removeAll(QString());
    SettingsData d;
    d.folders = fromList(folders);
    d.favorites = fromList(s.value(QStringLiteral("photos/favorites")).toStringList());
    d.deleted = fromList(s.value(QStringLiteral("photos/deleted")).toStringList());
    bool ok = false;
    d.row_height = s.value(QStringLiteral("view/rowHeight"), 190).toInt(&ok);
    if (!ok)
        d.row_height = 190;
    d.grouping = fromQString(s.value(QStringLiteral("view/grouping"), QStringLiteral("months")).toString());
    d.show_unreadable = s.value(QStringLiteral("view/showUnreadable"), false).toBool();
    return d;
}

namespace {

// Qt boş listeyi "@Invalid()" diye yazar; boş liste için anahtar hiç yazılmaz.
void storeList(QSettings& out, const QString& key, const rust::Vec<rust::String>& list)
{
    if (list.empty())
        out.remove(key);
    else
        out.setValue(key, toList(list));
}

bool store_settings(QSettings& out, const SettingsData& data)
{
    storeList(out, QStringLiteral("library/folders"), data.folders);
    storeList(out, QStringLiteral("photos/favorites"), data.favorites);
    storeList(out, QStringLiteral("photos/deleted"), data.deleted);
    out.setValue(QStringLiteral("view/rowHeight"), data.row_height);
    out.setValue(QStringLiteral("view/grouping"), toQString(rust::Str(data.grouping)));
    if (data.show_unreadable)
        out.setValue(QStringLiteral("view/showUnreadable"), true);
    else
        out.remove(QStringLiteral("view/showUnreadable"));
    out.sync();
    return out.status() == QSettings::NoError;
}

} // namespace

bool write_settings(rust::Str path, const SettingsData& data)
{
    QSettings out(toQString(path), QSettings::IniFormat);
    out.clear();
    return store_settings(out, data);
}

bool update_settings(rust::Str path, const SettingsData& data)
{
    QSettings out(toQString(path), QSettings::IniFormat);
    return store_settings(out, data);
}

WindowRect read_window_rect(rust::Str path)
{
    QSettings s(toQString(path), QSettings::IniFormat);
    const QVariant v = s.value(QStringLiteral("window/geometry"));
    WindowRect r{false, 0, 0, 0, 0};
    if (v.metaType().id() == QMetaType::QRect) {
        const QRect q = v.toRect();
        if (q.isValid() && q.width() > 0 && q.height() > 0)
            r = WindowRect{true, q.x(), q.y(), q.width(), q.height()};
    }
    return r;
}

bool write_window_rect(rust::Str path, std::int32_t x, std::int32_t y, std::int32_t w, std::int32_t h)
{
    QSettings out(toQString(path), QSettings::IniFormat);
    out.setValue(QStringLiteral("window/geometry"), QRect(x, y, w, h));
    out.sync();
    return out.status() == QSettings::NoError;
}

rust::String default_settings_path()
{
    const QSettings s(QSettings::IniFormat, QSettings::UserScope, QStringLiteral("Ro-ASD"),
                      QStringLiteral("ro-gallery"));
    return fromQString(s.fileName());
}

rust::Slice<const std::uint8_t> ThumbImage::rgba() const
{
    return rust::Slice<const std::uint8_t>(image_.constBits(), size_t(image_.sizeInBytes()));
}

ImageSize oriented_size(rust::Str path)
{
    QImageReader reader(toQString(path));
    reader.setAutoTransform(true);
    QSize s = reader.size();
    if (reader.transformation() & QImageIOHandler::TransformationRotate90)
        s.transpose();
    return ImageSize{s.width(), s.height()};
}

std::unique_ptr<ThumbImage> load_scaled(rust::Str path, std::int32_t max_side)
{
    QImageReader reader(toQString(path));
    reader.setAutoTransform(true);
    // size() ve setScaledSize() döndürme uygulanmadan önceki koordinatlardadır; hedef
    // çevrilmez (çevrilirse 90° döndürülmüş fotoğraflar basık çıkar).
    const QSize orig = reader.size();
    if (orig.isValid() && max_side > 0 && (orig.width() > max_side || orig.height() > max_side))
        reader.setScaledSize(orig.scaled(max_side, max_side, Qt::KeepAspectRatio));
    QImage img = reader.read();
    if (img.isNull())
        return nullptr;
    // Ölçekli çözmeyi desteklemeyen biçimler (ör. bazı eklentiler) tam boyutta gelir.
    if (max_side > 0 && (img.width() > max_side || img.height() > max_side))
        img = img.scaled(max_side, max_side, Qt::KeepAspectRatio, Qt::SmoothTransformation);
    img = img.convertToFormat(QImage::Format_RGBA8888);
    if (img.isNull())
        return nullptr;
    return std::make_unique<ThumbImage>(std::move(img));
}

} // namespace ro
