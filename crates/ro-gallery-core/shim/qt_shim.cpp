#include "ro-gallery-core/shim/qt_shim.h"
#include "ro-gallery-core/src/qt.rs.h"

#include <QCoreApplication>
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

ImageSize image_size(rust::Str path)
{
    QImageReader reader(toQString(path));
    reader.setAutoTransform(true);
    const QSize s = reader.size();
    return ImageSize{s.width(), s.height()};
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
    d.row_height = s.value(QStringLiteral("view/rowHeight"), 190).toInt();
    d.grouping = fromQString(s.value(QStringLiteral("view/grouping"), QStringLiteral("months")).toString());
    return d;
}

bool write_settings(rust::Str path, const SettingsData& data)
{
    QSettings out(toQString(path), QSettings::IniFormat);
    out.clear();
    out.setValue(QStringLiteral("library/folders"), toList(data.folders));
    out.setValue(QStringLiteral("photos/favorites"), toList(data.favorites));
    out.setValue(QStringLiteral("photos/deleted"), toList(data.deleted));
    out.setValue(QStringLiteral("view/rowHeight"), data.row_height);
    out.setValue(QStringLiteral("view/grouping"), toQString(rust::Str(data.grouping)));
    out.sync();
    return out.status() == QSettings::NoError;
}

} // namespace ro
