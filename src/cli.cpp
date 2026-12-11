#include "cli.h"

#include "exifdate.h"
#include "library.h"
#include "settings.h"

#include <QCoreApplication>
#include <QHash>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QSettings>
#include <QStringList>
#include <algorithm>
#include <cstdio>

namespace {

const QString kDateFormat = QStringLiteral("yyyy-MM-ddTHH:mm:ss");

void printJson(const QJsonObject& obj)
{
    const QByteArray out = QJsonDocument(obj).toJson(QJsonDocument::Indented);
    std::fwrite(out.constData(), 1, size_t(out.size()), stdout);
    std::fflush(stdout);
}

int usage(const char* msg)
{
    std::fprintf(stderr, "ro-gallery: %s\n", msg);
    return 2;
}

QJsonArray indicesOf(const QVector<Photo>& subset, const QHash<QString, int>& indexByPath)
{
    QJsonArray arr;
    for (const Photo& p : subset)
        arr.append(indexByPath.value(p.path, -1));
    return arr;
}

QStringList sorted(QStringList list)
{
    std::sort(list.begin(), list.end());
    return list;
}

int dumpLibrary(const QStringList& args)
{
    QString settingsPath;
    QStringList searches;
    QStringList roots;
    for (int i = 0; i < args.size(); ++i) {
        const QString& a = args.at(i);
        if (a == QLatin1String("--settings") || a == QLatin1String("--search")) {
            if (i + 1 >= args.size())
                return usage("--settings ve --search bir değer ister");
            if (a == QLatin1String("--settings"))
                settingsPath = args.at(++i);
            else
                searches.append(args.at(++i));
        } else {
            roots.append(a);
        }
    }
    if (roots.isEmpty())
        return usage("--dump-library en az bir kök klasör ister");

    QSet<QString> fav;
    QSet<QString> del;
    if (!settingsPath.isEmpty()) {
        const Settings s(settingsPath);
        const QStringList f = s.favorites();
        const QStringList d = s.deleted();
        fav = QSet<QString>(f.begin(), f.end());
        del = QSet<QString>(d.begin(), d.end());
    }

    const QVector<Photo> photos = library::scanFolders(roots);
    QHash<QString, int> indexByPath;
    QJsonArray photoArr;
    for (int i = 0; i < photos.size(); ++i) {
        const Photo& p = photos.at(i);
        indexByPath.insert(p.path, i);
        photoArr.append(QJsonObject{
            {QStringLiteral("path"), p.path},
            {QStringLiteral("root"), p.root},
            {QStringLiteral("folder"), p.folder},
            {QStringLiteral("name"), p.name},
            {QStringLiteral("size"), double(p.size)},
            {QStringLiteral("dt"), p.dt.toString(kDateFormat)},
            {QStringLiteral("width"), p.width},
            {QStringLiteral("height"), p.height},
        });
    }

    QJsonObject groups;
    for (const QString& mode : {QStringLiteral("years"), QStringLiteral("months"), QStringLiteral("days")}) {
        QJsonArray arr;
        for (const library::Group& g : library::groupPhotos(photos, mode)) {
            arr.append(QJsonObject{
                {QStringLiteral("label"), g.label},
                {QStringLiteral("subtitle"), g.subtitle},
                {QStringLiteral("photos"), indicesOf(g.photos, indexByPath)},
            });
        }
        groups.insert(mode, arr);
    }

    QJsonObject filters;
    const QStringList kinds = {
        QStringLiteral("library"),        QStringLiteral("photos"),
        QStringLiteral("videos"),         QStringLiteral("favorites"),
        QStringLiteral("deleted"),        QStringLiteral("util:live"),
        QStringLiteral("util:panoramas"), QStringLiteral("util:screenshots"),
        QStringLiteral("util:360"),
    };
    for (const QString& kind : kinds)
        filters.insert(kind, indicesOf(library::applyFilter(photos, kind, QString(), fav, del), indexByPath));
    for (const QString& root : roots) {
        for (const QString& kind : {QStringLiteral("source"), QStringLiteral("album")}) {
            filters.insert(kind + QLatin1Char(':') + root,
                           indicesOf(library::applyFilter(photos, kind, root, fav, del), indexByPath));
        }
    }

    QJsonObject search;
    const QVector<Photo> visible =
        library::applyFilter(photos, QStringLiteral("library"), QString(), fav, del);
    for (const QString& term : searches)
        search.insert(term, indicesOf(library::applySearch(visible, term), indexByPath));

    printJson(QJsonObject{
        {QStringLiteral("photos"), photoArr},
        {QStringLiteral("groups"), groups},
        {QStringLiteral("filters"), filters},
        {QStringLiteral("search"), search},
    });
    return 0;
}

int dumpSettings(const QStringList& args)
{
    if (args.size() != 2)
        return usage("--dump-settings GİRİŞ.ini ÇIKIŞ.ini ister");
    const Settings in(args.at(0));
    printJson(QJsonObject{
        {QStringLiteral("folders"), QJsonArray::fromStringList(in.folders())},
        {QStringLiteral("favorites"), QJsonArray::fromStringList(sorted(in.favorites()))},
        {QStringLiteral("deleted"), QJsonArray::fromStringList(sorted(in.deleted()))},
        {QStringLiteral("rowHeight"), in.rowHeight()},
        {QStringLiteral("grouping"), in.grouping()},
    });

    // Qt'nin INI yazım biçimini kaydetmek için okunanı sıralı listelerle yeniden yaz.
    QSettings out(args.at(1), QSettings::IniFormat);
    out.clear();
    out.setValue(QStringLiteral("library/folders"), in.folders());
    out.setValue(QStringLiteral("photos/favorites"), sorted(in.favorites()));
    out.setValue(QStringLiteral("photos/deleted"), sorted(in.deleted()));
    out.setValue(QStringLiteral("view/rowHeight"), in.rowHeight());
    out.setValue(QStringLiteral("view/grouping"), in.grouping());
    out.sync();
    return out.status() == QSettings::NoError ? 0 : 1;
}

int exifDates(const QStringList& args)
{
    if (args.isEmpty())
        return usage("--exif-date en az bir dosya ister");
    QJsonObject result;
    for (const QString& f : args) {
        const QDateTime dt = exifDateOnly(f);
        result.insert(f, dt.isValid() ? QJsonValue(dt.toString(kDateFormat)) : QJsonValue());
    }
    printJson(result);
    return 0;
}

int isImage(const QStringList& args)
{
    QJsonObject result;
    for (const QString& f : args)
        result.insert(f, library::isImageFile(f));
    printJson(result);
    return 0;
}

} // namespace

int runParityCli(int argc, char** argv)
{
    if (argc < 2)
        return -1;
    const QByteArray cmd(argv[1]);
    if (cmd != "--dump-library" && cmd != "--dump-settings" && cmd != "--exif-date"
        && cmd != "--is-image")
        return -1;

    QCoreApplication app(argc, argv);
    QStringList args = app.arguments().mid(2);
    if (cmd == "--dump-library")
        return dumpLibrary(args);
    if (cmd == "--dump-settings")
        return dumpSettings(args);
    if (cmd == "--exif-date")
        return exifDates(args);
    return isImage(args);
}
