#include "ro-gallery/shim/mpv_item.h"
#include "ro-gallery/shim/mpris.h"

#include <QByteArray>
#include <QGuiApplication>
#include <QtGui/qguiapplication_platform.h>
#include <QJsonObject>
#include <QMetaObject>
#include <QOpenGLContext>
#include <QOpenGLFramebufferObject>
#include <QPointer>
#include <QQuickWindow>
#include <QUrl>
#include <QtQml>

#include <mpv/client.h>
#include <mpv/render_gl.h>

#include <algorithm>
#include <clocale>
#include <cmath>
#include <mutex>
#include <vector>

namespace ro_gui {

// mpv tanıtıcısı öğe ile çizici arasında paylaşılır. Hangisi önce yok edilirse edilsin, çizim
// bağlamı (çizim iş parçacığında) önce, mpv tanıtıcısı en son serbest bırakılır. mpv'nin geri
// çağrıları (kendi iş parçacığından) öğeye yalnız bu kilitle ve kuyruğa alınmış çağrıyla ulaşır.
struct MpvShared {
    mpv_handle* mpv = nullptr;
    std::mutex lock;
    MpvItem* item = nullptr;

    ~MpvShared()
    {
        if (mpv)
            mpv_terminate_destroy(mpv);
    }

    // `slot` adlı yuvayı öğenin (arayüz) iş parçacığında çağırır; öğe gittiyse hiçbir şey yapmaz.
    void post(const char* slot)
    {
        std::lock_guard<std::mutex> guard(lock);
        if (item)
            QMetaObject::invokeMethod(item, slot, Qt::QueuedConnection);
    }
};

namespace {

void onWakeup(void* data)
{
    static_cast<MpvShared*>(data)->post("processEvents");
}

void onRenderUpdate(void* data)
{
    static_cast<MpvShared*>(data)->post("update");
}

void* getProcAddress(void*, const char* name)
{
    QOpenGLContext* ctx = QOpenGLContext::currentContext();
    return ctx ? reinterpret_cast<void*>(ctx->getProcAddress(QByteArray(name))) : nullptr;
}

QString nodeString(const mpv_node& n)
{
    return n.format == MPV_FORMAT_STRING ? QString::fromUtf8(n.u.string) : QString();
}

// mpv'nin `track-list` düğümünden arayüzün gereken alanları.
QJsonArray tracksFrom(const mpv_node* list)
{
    QJsonArray out;
    if (!list || list->format != MPV_FORMAT_NODE_ARRAY)
        return out;
    for (int i = 0; i < list->u.list->num; ++i) {
        const mpv_node& t = list->u.list->values[i];
        if (t.format != MPV_FORMAT_NODE_MAP)
            continue;
        QJsonObject o;
        for (int k = 0; k < t.u.list->num; ++k) {
            const QByteArray key(t.u.list->keys[k]);
            const mpv_node& v = t.u.list->values[k];
            if (key == "id" && v.format == MPV_FORMAT_INT64)
                o.insert(QStringLiteral("id"), qint64(v.u.int64));
            else if (key == "type" || key == "title" || key == "lang" || key == "codec")
                o.insert(QString::fromUtf8(key), nodeString(v));
            else if (key == "external" && v.format == MPV_FORMAT_FLAG)
                o.insert(QStringLiteral("external"), bool(v.u.flag));
        }
        out.append(o);
    }
    return out;
}

QByteArray toMpvPath(const QString& source)
{
    const QUrl url(source);
    return (url.isLocalFile() ? url.toLocalFile() : source).toUtf8();
}

enum Observed : std::uint64_t {
    ObsPause = 1,
    ObsTime,
    ObsDuration,
    ObsVolume,
    ObsMute,
    ObsSpeed,
    ObsTracks,
    ObsSid,
    ObsAid,
    ObsEof,
};

} // namespace

class MpvRenderer : public QQuickFramebufferObject::Renderer
{
public:
    explicit MpvRenderer(std::shared_ptr<MpvShared> shared)
        : shared_(std::move(shared))
    {
    }

    ~MpvRenderer() override
    {
        // Çizim iş parçacığı, OpenGL bağlamı geçerli: bağlam mpv tanıtıcısından önce bırakılır.
        if (ctx_) {
            mpv_render_context_set_update_callback(ctx_, nullptr, nullptr);
            mpv_render_context_free(ctx_);
        }
    }

    QOpenGLFramebufferObject* createFramebufferObject(const QSize& size) override
    {
        if (!ctx_ && shared_->mpv) {
            mpv_opengl_init_params gl{getProcAddress, nullptr};
            int advanced = 0;
            // Görüntü sunucusunun tanıtıcısı: donanım çözücü (VA-API) kareleri kopyasız paylaşabilsin.
            mpv_render_param display{MPV_RENDER_PARAM_INVALID, nullptr};
            const QString platform = QGuiApplication::platformName();
            if (platform == QLatin1String("xcb")) {
                if (auto* x11 = qGuiApp->nativeInterface<QNativeInterface::QX11Application>())
                    display = {MPV_RENDER_PARAM_X11_DISPLAY, x11->display()};
            } else if (platform == QLatin1String("wayland")) {
                if (auto* wl = qGuiApp->nativeInterface<QNativeInterface::QWaylandApplication>())
                    display = {MPV_RENDER_PARAM_WL_DISPLAY, wl->display()};
            }
            mpv_render_param params[] = {
                {MPV_RENDER_PARAM_API_TYPE, const_cast<char*>(MPV_RENDER_API_TYPE_OPENGL)},
                {MPV_RENDER_PARAM_OPENGL_INIT_PARAMS, &gl},
                {MPV_RENDER_PARAM_ADVANCED_CONTROL, &advanced},
                display,
                {MPV_RENDER_PARAM_INVALID, nullptr},
            };
            if (mpv_render_context_create(&ctx_, shared_->mpv, params) >= 0) {
                mpv_render_context_set_update_callback(ctx_, onRenderUpdate, shared_.get());
                shared_->post("renderReady");
            } else {
                ctx_ = nullptr;
                qWarning("ro-gallery: mpv çizim bağlamı oluşturulamadı (OpenGL gerekli)");
            }
        }
        QOpenGLFramebufferObjectFormat format;
        format.setAttachment(QOpenGLFramebufferObject::NoAttachment);
        return new QOpenGLFramebufferObject(size, format);
    }

    void render() override
    {
        if (!ctx_)
            return;
        QOpenGLFramebufferObject* fbo = framebufferObject();
        mpv_opengl_fbo target{int(fbo->handle()), fbo->width(), fbo->height(), 0};
        int flip = 0; // Qt 6'nın FBO dokusu zaten doğru yönde; aynalama yok.
        mpv_render_param params[] = {
            {MPV_RENDER_PARAM_OPENGL_FBO, &target},
            {MPV_RENDER_PARAM_FLIP_Y, &flip},
            {MPV_RENDER_PARAM_INVALID, nullptr},
        };
        mpv_render_context_render(ctx_, params);
    }

private:
    std::shared_ptr<MpvShared> shared_;
    mpv_render_context* ctx_ = nullptr;
};

MpvItem::MpvItem(QQuickItem* parent)
    : QQuickFramebufferObject(parent)
    , shared_(std::make_shared<MpvShared>())
{
    // mpv sayıları C yerel ayarıyla çözer; QApplication yerel ayarı değiştirmiş olabilir.
    std::setlocale(LC_NUMERIC, "C");
    mpv_handle* mpv = mpv_create();
    if (!mpv) {
        error_ = QStringLiteral("mpv başlatılamadı");
        return;
    }
    const std::pair<const char*, const char*> options[] = {
        {"vo", "libmpv"},
        // Az GPU: hızlı ölçekleme (bilinear) ve titreştirmesiz çizim; galeri için yeterli kalite.
        {"profile", "fast"},
        {"hwdec", "auto-safe"},
        {"config", "no"},
        {"terminal", "no"},
        {"osc", "no"},
        {"input-default-bindings", "no"},
        {"input-vo-keyboard", "no"},
        {"load-scripts", "no"},
        {"ytdl", "no"},
        {"idle", "yes"},
        {"keep-open", "yes"},
        // 360° fotoğraflar da bu öğede gösterilir: görsel süresiz ekranda kalır.
        {"image-display-duration", "inf"},
        // Videonun yanındaki altyazılar (aynı ad ya da adı içeren) kendiliğinden yüklenir.
        {"sub-auto", "fuzzy"},
        {"sub-file-paths", "sub:subs:subtitles:Altyazı:Altyazılar"},
        // Düşük bellek: yerel dosyada büyük ön belleğe gerek yok.
        {"demuxer-max-bytes", "64MiB"},
        {"demuxer-max-back-bytes", "16MiB"},
        // mpv'nin yerleşik betikleri (otomatik profiller) libmpv'de gerekmez.
        {"load-auto-profiles", "no"},
    };
    for (const auto& [name, value] : options) {
        const int r = mpv_set_option_string(mpv, name, value);
        if (r < 0)
            qWarning("ro-gallery: mpv seçeneği %s=%s: %s", name, value, mpv_error_string(r));
    }
    // Ses karıştırıcıda görünen ad: uygulamanın sistem diline göre görünen adı (Galeri / Gallery).
    const QByteArray audioClientName = QGuiApplication::applicationDisplayName().toUtf8();
    if (!audioClientName.isEmpty())
        mpv_set_option_string(mpv, "audio-client-name", audioClientName.constData());
    if (const int r = mpv_initialize(mpv); r < 0) {
        qWarning("ro-gallery: mpv başlatılamadı: %s", mpv_error_string(r));
        mpv_terminate_destroy(mpv);
        error_ = QStringLiteral("mpv başlatılamadı");
        return;
    }
    shared_->mpv = mpv;
    shared_->item = this;
    // mpv'nin uyarı ve hataları standart hataya yazılır (açılamayan videonun nedeni orada görünür).
    // Sorun ararken RO_GALLERY_MPV_LOG=info (ya da v, debug) daha ayrıntılı kayıt verir.
    const QByteArray level = qgetenv("RO_GALLERY_MPV_LOG");
    mpv_request_log_messages(mpv, level.isEmpty() ? "warn" : level.constData());
    mpv_observe_property(mpv, ObsPause, "pause", MPV_FORMAT_FLAG);
    mpv_observe_property(mpv, ObsTime, "time-pos", MPV_FORMAT_DOUBLE);
    mpv_observe_property(mpv, ObsDuration, "duration", MPV_FORMAT_DOUBLE);
    mpv_observe_property(mpv, ObsVolume, "volume", MPV_FORMAT_DOUBLE);
    mpv_observe_property(mpv, ObsMute, "mute", MPV_FORMAT_FLAG);
    mpv_observe_property(mpv, ObsSpeed, "speed", MPV_FORMAT_DOUBLE);
    mpv_observe_property(mpv, ObsTracks, "track-list", MPV_FORMAT_NODE);
    mpv_observe_property(mpv, ObsSid, "sid", MPV_FORMAT_STRING);
    mpv_observe_property(mpv, ObsAid, "aid", MPV_FORMAT_STRING);
    mpv_observe_property(mpv, ObsEof, "eof-reached", MPV_FORMAT_FLAG);
    mpv_set_wakeup_callback(mpv, onWakeup, shared_.get());
    new Mpris(this); // öğeyle birlikte yok edilir; servis yalnız oynatıcı varken görünür
}

MpvItem::~MpvItem()
{
    if (shared_->mpv) {
        mpv_set_wakeup_callback(shared_->mpv, nullptr, nullptr);
        command({"stop"});
    }
    std::lock_guard<std::mutex> guard(shared_->lock);
    shared_->item = nullptr;
}

QQuickFramebufferObject::Renderer* MpvItem::createRenderer() const
{
    return new MpvRenderer(shared_);
}

void MpvItem::command(std::initializer_list<QByteArray> args)
{
    if (!shared_->mpv)
        return;
    std::vector<const char*> argv;
    for (const QByteArray& a : args)
        argv.push_back(a.constData());
    argv.push_back(nullptr);
    mpv_command_async(shared_->mpv, 0, argv.data());
}

void MpvItem::setSource(const QString& source)
{
    if (source == source_)
        return;
    source_ = source;
    Q_EMIT sourceChanged();
    setLoaded(false);
    setEnded(false);
    setError(QString());
    position_ = 0;
    Q_EMIT positionChanged();
    if (source.isEmpty())
        command({"stop"});
    else if (renderReady_)
        load();
    // Bağlam henüz yoksa dosya renderReady() içinde yüklenir.
}

void MpvItem::renderReady()
{
    if (renderReady_)
        return;
    renderReady_ = true;
    if (!source_.isEmpty())
        load();
}

void MpvItem::load()
{
    if (!shared_->mpv)
        return;
    if (sphere_) {
        // Çıktı boyutu öğeye göre (en çok 1920 geniş); bakış komutlarla değiştirilir, süzgeç
        // yeniden kurulmaz. Etiket: @v360.
        const double dpr = window() ? window()->devicePixelRatio() : 1.0;
        const int w = std::clamp(int(std::lround(width() * dpr)) & ~1, 320, 1920);
        const int h = std::max(180, int(std::lround(double(w) * height() / std::max(1.0, width()))) & ~1);
        const double vfov = 2 * std::atan(std::tan(hfov_ * M_PI / 360) * h / w) * 180 / M_PI;
        const QByteArray vf = QByteArray("@v360:v360=input=e:output=flat:interp=linear")
                              + ":w=" + QByteArray::number(w) + ":h=" + QByteArray::number(h)
                              + ":h_fov=" + QByteArray::number(hfov_, 'f', 2)
                              + ":v_fov=" + QByteArray::number(vfov, 'f', 2)
                              + ":yaw=" + QByteArray::number(yaw_, 'f', 2)
                              + ":pitch=" + QByteArray::number(pitch_, 'f', 2);
        mpv_set_property_string(shared_->mpv, "vf", vf.constData());
    } else {
        mpv_set_property_string(shared_->mpv, "vf", "");
    }
    command({"loadfile", toMpvPath(source_)});
}

void MpvItem::setSphere(bool sphere)
{
    if (sphere == sphere_)
        return;
    sphere_ = sphere;
    yaw_ = 0;
    pitch_ = 0;
    hfov_ = 100;
    Q_EMIT sphereChanged();
    // Kaynak önce değiştiyse süzgeç yeni duruma göre kurulsun (bağlamaların sırası belirsiz).
    if (renderReady_ && !source_.isEmpty())
        load();
}

void MpvItem::applyView()
{
    const double w = std::max(1.0, width());
    const double vfov = 2 * std::atan(std::tan(hfov_ * M_PI / 360) * height() / w) * 180 / M_PI;
    const std::pair<const char*, double> values[] = {
        {"yaw", yaw_}, {"pitch", pitch_}, {"h_fov", hfov_}, {"v_fov", vfov}};
    for (const auto& [name, value] : values)
        command({"vf-command", "v360", name, QByteArray::number(value, 'f', 2)});
}

void MpvItem::look(double dyaw, double dpitch)
{
    if (!sphere_)
        return;
    yaw_ = std::remainder(yaw_ + dyaw, 360.0);
    pitch_ = std::clamp(pitch_ + dpitch, -89.0, 89.0);
    applyView();
}

void MpvItem::zoomView(double factor)
{
    if (!sphere_ || factor <= 0)
        return;
    hfov_ = std::clamp(hfov_ / factor, 30.0, 120.0);
    applyView();
}

void MpvItem::setPaused(bool paused)
{
    if (!shared_->mpv)
        return;
    int flag = paused ? 1 : 0;
    mpv_set_property_async(shared_->mpv, 0, "pause", MPV_FORMAT_FLAG, &flag);
}

void MpvItem::togglePause()
{
    if (ended_) {
        // Sonda: baştan oynat.
        seek(0);
        setPaused(false);
        return;
    }
    setPaused(!paused_);
}

void MpvItem::setVolume(int volume)
{
    if (!shared_->mpv)
        return;
    double v = std::clamp(volume, 0, 100);
    mpv_set_property_async(shared_->mpv, 0, "volume", MPV_FORMAT_DOUBLE, &v);
}

void MpvItem::setMuted(bool muted)
{
    if (!shared_->mpv)
        return;
    int flag = muted ? 1 : 0;
    mpv_set_property_async(shared_->mpv, 0, "mute", MPV_FORMAT_FLAG, &flag);
}

void MpvItem::setSpeed(double speed)
{
    if (!shared_->mpv)
        return;
    double s = std::clamp(speed, 0.25, 4.0);
    mpv_set_property_async(shared_->mpv, 0, "speed", MPV_FORMAT_DOUBLE, &s);
}

void MpvItem::setSubtitleId(int id)
{
    if (shared_->mpv)
        mpv_set_property_string(shared_->mpv, "sid", id > 0 ? QByteArray::number(id).constData() : "no");
}

void MpvItem::setAudioId(int id)
{
    if (shared_->mpv)
        mpv_set_property_string(shared_->mpv, "aid", id > 0 ? QByteArray::number(id).constData() : "no");
}

void MpvItem::setSubtitleFont(const QString& family)
{
    if (family == subtitleFont_)
        return;
    subtitleFont_ = family;
    if (shared_->mpv && !family.isEmpty())
        mpv_set_property_string(shared_->mpv, "sub-font", family.toUtf8().constData());
    Q_EMIT subtitleFontChanged();
}

void MpvItem::setMediaTitle(const QString& title)
{
    if (title != mediaTitle_) {
        mediaTitle_ = title;
        Q_EMIT mediaTitleChanged();
    }
}

void MpvItem::setArtUrl(const QString& url)
{
    if (url != artUrl_) {
        artUrl_ = url;
        Q_EMIT artUrlChanged();
    }
}

void MpvItem::seek(double seconds, bool relative)
{
    command({"seek", QByteArray::number(seconds, 'f', 3), relative ? "relative" : "absolute"});
}

void MpvItem::addSubtitle(const QString& source)
{
    command({"sub-add", toMpvPath(source), "select"});
}

void MpvItem::setSubtitleMargin(double pixels)
{
    if (!shared_->mpv || height() <= 0)
        return;
    // mpv'nin altyazı ölçüsü öğe yüksekliğini 720 kabul eder; varsayılan kenar boşluğu 22'dir.
    const double scaled = std::max(22.0, pixels * 720.0 / height());
    mpv_set_property_string(shared_->mpv, "sub-margin-y", QByteArray::number(int(std::lround(scaled))).constData());
}

void MpvItem::setLoaded(bool loaded)
{
    if (loaded_ != loaded) {
        loaded_ = loaded;
        Q_EMIT loadedChanged();
    }
}

void MpvItem::setEnded(bool ended)
{
    if (ended_ != ended) {
        ended_ = ended;
        Q_EMIT endedChanged();
    }
}

void MpvItem::setError(const QString& error)
{
    if (error_ != error) {
        error_ = error;
        Q_EMIT errorChanged();
    }
}

void MpvItem::processEvents()
{
    if (!shared_->mpv)
        return;
    for (;;) {
        mpv_event* ev = mpv_wait_event(shared_->mpv, 0);
        if (ev->event_id == MPV_EVENT_NONE)
            break;
        switch (ev->event_id) {
        case MPV_EVENT_FILE_LOADED:
            setLoaded(true);
            setError(QString());
            break;
        case MPV_EVENT_PLAYBACK_RESTART:
            Q_EMIT seeked();
            break;
        case MPV_EVENT_LOG_MESSAGE: {
            const auto* msg = static_cast<mpv_event_log_message*>(ev->data);
            if (msg)
                qWarning("ro-gallery: mpv [%s] %s", msg->prefix, QByteArray(msg->text).trimmed().constData());
            break;
        }
        case MPV_EVENT_END_FILE: {
            const auto* end = static_cast<mpv_event_end_file*>(ev->data);
            if (end && end->reason == MPV_END_FILE_REASON_ERROR) {
                setLoaded(false);
                setError(QString::fromUtf8(mpv_error_string(end->error)));
            }
            break;
        }
        case MPV_EVENT_PROPERTY_CHANGE: {
            const auto* p = static_cast<mpv_event_property*>(ev->data);
            const bool none = p->format == MPV_FORMAT_NONE;
            switch (ev->reply_userdata) {
            case ObsPause: {
                const bool v = !none && *static_cast<int*>(p->data);
                if (v != paused_) {
                    paused_ = v;
                    Q_EMIT pausedChanged();
                }
                break;
            }
            case ObsTime: {
                const double v = none ? 0 : *static_cast<double*>(p->data);
                // Oynarken saniyede ~4 güncelleme yeter; duraklatılmışken (atlama) hemen.
                if (std::abs(v - position_) >= 0.25 || paused_ || v < position_) {
                    position_ = v;
                    Q_EMIT positionChanged();
                }
                break;
            }
            case ObsDuration:
                duration_ = none ? 0 : *static_cast<double*>(p->data);
                Q_EMIT durationChanged();
                break;
            case ObsVolume:
                if (!none) {
                    volume_ = int(std::lround(*static_cast<double*>(p->data)));
                    Q_EMIT volumeChanged();
                }
                break;
            case ObsMute:
                muted_ = !none && *static_cast<int*>(p->data);
                Q_EMIT mutedChanged();
                break;
            case ObsSpeed:
                if (!none) {
                    speed_ = *static_cast<double*>(p->data);
                    Q_EMIT speedChanged();
                }
                break;
            case ObsTracks:
                tracks_ = none ? QJsonArray() : tracksFrom(static_cast<mpv_node*>(p->data));
                Q_EMIT tracksChanged();
                break;
            case ObsSid:
            case ObsAid: {
                const int id = none ? 0 : QByteArray(*static_cast<char**>(p->data)).toInt();
                int& slot = ev->reply_userdata == ObsSid ? subtitleId_ : audioId_;
                if (slot != id) {
                    slot = id;
                    if (ev->reply_userdata == ObsSid)
                        Q_EMIT subtitleIdChanged();
                    else
                        Q_EMIT audioIdChanged();
                }
                break;
            }
            case ObsEof:
                setEnded(!none && *static_cast<int*>(p->data));
                break;
            default:
                break;
            }
            break;
        }
        default:
            break;
        }
    }
}

void register_player_types()
{
    qmlRegisterType<MpvItem>("org.roasd.RoGallery.Player", 1, 0, "MpvItem");
}

} // namespace ro_gui
