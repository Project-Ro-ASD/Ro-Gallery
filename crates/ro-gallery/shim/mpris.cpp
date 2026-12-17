#include "ro-gallery/shim/mpris.h"
#include "ro-gallery/shim/mpv_item.h"

#include <QCoreApplication>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QGuiApplication>
#include <QQuickWindow>

#include <algorithm>
#include <cmath>

namespace ro_gui {

namespace {

const QString kPath = QStringLiteral("/org/mpris/MediaPlayer2");

} // namespace

MprisRoot::MprisRoot(QObject* parent)
    : QDBusAbstractAdaptor(parent)
{
}

QString MprisRoot::identity() const
{
    // Plasma medya denetimlerinde görünen ad: sistem diline göre (Galeri / Gallery).
    return QGuiApplication::applicationDisplayName();
}

void MprisRoot::Raise()
{
    Mpris::raiseWindow(parent());
}

MprisPlayer::MprisPlayer(QObject* parent, MpvItem* item)
    : QDBusAbstractAdaptor(parent)
    , item_(item)
{
}

QString MprisPlayer::playbackStatus() const
{
    if (!item_ || !item_->loaded())
        return QStringLiteral("Stopped");
    return item_->paused() || item_->ended() ? QStringLiteral("Paused") : QStringLiteral("Playing");
}

double MprisPlayer::rate() const
{
    return item_ ? item_->speed() : 1.0;
}

void MprisPlayer::setRate(double rate)
{
    if (item_ && rate > 0)
        item_->setSpeed(rate);
}

QVariantMap MprisPlayer::metadata() const
{
    QVariantMap m;
    if (!item_ || item_->source().isEmpty())
        return m;
    m.insert(QStringLiteral("mpris:trackid"),
             QVariant::fromValue(QDBusObjectPath(item_->property("mprisTrackId").toString())));
    m.insert(QStringLiteral("xesam:title"), item_->mediaTitle());
    m.insert(QStringLiteral("xesam:url"), item_->source());
    if (item_->duration() > 0)
        m.insert(QStringLiteral("mpris:length"), qlonglong(std::llround(item_->duration() * 1e6)));
    if (!item_->artUrl().isEmpty())
        m.insert(QStringLiteral("mpris:artUrl"), item_->artUrl());
    return m;
}

double MprisPlayer::volume() const
{
    if (!item_)
        return 0;
    return item_->muted() ? 0.0 : item_->volume() / 100.0;
}

void MprisPlayer::setVolume(double volume)
{
    if (!item_)
        return;
    item_->setMuted(false);
    item_->setVolume(int(std::lround(std::clamp(volume, 0.0, 1.0) * 100)));
}

qlonglong MprisPlayer::position() const
{
    return item_ ? qlonglong(std::llround(item_->position() * 1e6)) : 0;
}

bool MprisPlayer::canSeek() const
{
    return item_ && item_->duration() > 0;
}

void MprisPlayer::notify(const QStringList& names)
{
    QVariantMap changed;
    for (const QString& name : names) {
        const QByteArray prop = name.toLatin1();
        changed.insert(name, property(prop.constData()));
    }
    QDBusMessage msg = QDBusMessage::createSignal(kPath, QStringLiteral("org.freedesktop.DBus.Properties"),
                                                  QStringLiteral("PropertiesChanged"));
    msg << QStringLiteral("org.mpris.MediaPlayer2.Player") << changed << QStringList();
    QDBusConnection::sessionBus().send(msg);
}

void MprisPlayer::Next()
{
    if (item_)
        Q_EMIT item_->nextRequested();
}

void MprisPlayer::Previous()
{
    if (item_)
        Q_EMIT item_->previousRequested();
}

void MprisPlayer::Pause()
{
    if (item_)
        item_->setPaused(true);
}

void MprisPlayer::PlayPause()
{
    if (item_)
        item_->togglePause();
}

void MprisPlayer::Stop()
{
    if (item_)
        item_->setPaused(true);
}

void MprisPlayer::Play()
{
    if (!item_)
        return;
    if (item_->ended())
        item_->togglePause();
    else
        item_->setPaused(false);
}

void MprisPlayer::Seek(qlonglong offsetUs)
{
    if (item_)
        item_->seek(double(offsetUs) / 1e6, true);
}

void MprisPlayer::SetPosition(const QDBusObjectPath& trackId, qlonglong positionUs)
{
    if (!item_ || trackId.path() != item_->property("mprisTrackId").toString())
        return;
    if (positionUs < 0 || double(positionUs) / 1e6 > item_->duration())
        return;
    item_->seek(double(positionUs) / 1e6, false);
}

Mpris::Mpris(MpvItem* item)
    : QObject(item)
{
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.isConnected())
        return;
    new MprisRoot(this);
    player_ = new MprisPlayer(this, item);
    // Birden çok pencere/örnek çakışmasın diye süreç kimliği eklenir (MPRIS'in önerdiği biçim).
    service_ = QStringLiteral("org.mpris.MediaPlayer2.ro_gallery.instance%1")
                   .arg(QCoreApplication::applicationPid());
    if (!bus.registerObject(kPath, this) || !bus.registerService(service_)) {
        qWarning("ro-gallery: MPRIS servisi kaydedilemedi");
        bus.unregisterObject(kPath);
        service_.clear();
        return;
    }

    auto notify = [this](const QStringList& names) { player_->notify(names); };
    connect(item, &MpvItem::pausedChanged, this, [notify] { notify({QStringLiteral("PlaybackStatus")}); });
    connect(item, &MpvItem::endedChanged, this, [notify] { notify({QStringLiteral("PlaybackStatus")}); });
    connect(item, &MpvItem::loadedChanged, this, [notify] {
        notify({QStringLiteral("PlaybackStatus"), QStringLiteral("Metadata"), QStringLiteral("CanSeek")});
    });
    connect(item, &MpvItem::sourceChanged, this, [this, item, notify] {
        trackId_ = QStringLiteral("/org/roasd/RoGallery/track/%1").arg(++trackCounter_);
        item->setProperty("mprisTrackId", trackId_);
        notify({QStringLiteral("Metadata")});
    });
    connect(item, &MpvItem::durationChanged, this,
            [notify] { notify({QStringLiteral("Metadata"), QStringLiteral("CanSeek")}); });
    connect(item, &MpvItem::mediaTitleChanged, this, [notify] { notify({QStringLiteral("Metadata")}); });
    connect(item, &MpvItem::artUrlChanged, this, [notify] { notify({QStringLiteral("Metadata")}); });
    connect(item, &MpvItem::volumeChanged, this, [notify] { notify({QStringLiteral("Volume")}); });
    connect(item, &MpvItem::mutedChanged, this, [notify] { notify({QStringLiteral("Volume")}); });
    connect(item, &MpvItem::speedChanged, this, [notify] { notify({QStringLiteral("Rate")}); });
    connect(item, &MpvItem::seeked, this, [this] { Q_EMIT player_->Seeked(player_->position()); });
    trackId_ = QStringLiteral("/org/roasd/RoGallery/track/%1").arg(++trackCounter_);
    item->setProperty("mprisTrackId", trackId_);
}

Mpris::~Mpris()
{
    if (service_.isEmpty())
        return;
    QDBusConnection bus = QDBusConnection::sessionBus();
    bus.unregisterService(service_);
    bus.unregisterObject(kPath);
}

void Mpris::raiseWindow(QObject* from)
{
    auto* mpris = qobject_cast<Mpris*>(from);
    auto* item = mpris ? qobject_cast<QQuickItem*>(mpris->parent()) : nullptr;
    QQuickWindow* win = item ? item->window() : nullptr;
    if (!win)
        return;
    win->show();
    win->raise();
    win->requestActivate();
}

} // namespace ro_gui
