#pragma once
// libmpv oynatıcısı, Qt Quick öğesi olarak (QML: `import org.roasd.RoGallery.Player`, `MpvItem`).
//
// Görüntü mpv'nin OpenGL çizim arayüzüyle doğrudan sahne grafiğine çizilir (kare kopyası yok);
// donanım çözücü (VA-API) `hwdec=auto-safe` ile açıktır. mpv kendi denetimlerini ve tuşlarını
// çizmez/dinlemez (osc=no, input-default-bindings=no): arayüz QML'dedir.

// QString, QJsonArray'den önce: GCC 16'nın Qt başlıkları için -Wsfinae-incomplete uyarısı çıkmasın.
#include <QString>
#include <QJsonArray>
#include <QQuickFramebufferObject>

#include <memory>

namespace ro_gui {

struct MpvShared;

class MpvItem : public QQuickFramebufferObject
{
    Q_OBJECT
    // Yerel dosya yolu ya da file:// adresi; boş metin oynatmayı durdurur.
    Q_PROPERTY(QString source READ source WRITE setSource NOTIFY sourceChanged)
    Q_PROPERTY(bool paused READ paused WRITE setPaused NOTIFY pausedChanged)
    // Saniye. Oynarken ~4 kez/sn güncellenir.
    Q_PROPERTY(double position READ position NOTIFY positionChanged)
    Q_PROPERTY(double duration READ duration NOTIFY durationChanged)
    // 0–100.
    Q_PROPERTY(int volume READ volume WRITE setVolume NOTIFY volumeChanged)
    Q_PROPERTY(bool muted READ muted WRITE setMuted NOTIFY mutedChanged)
    Q_PROPERTY(double speed READ speed WRITE setSpeed NOTIFY speedChanged)
    // Altyazı ve ses parçaları: [{id, type: "sub"|"audio"|"video", title, lang, external}].
    Q_PROPERTY(QJsonArray tracks READ tracks NOTIFY tracksChanged)
    // Seçili altyazı / ses parçası; 0 = kapalı.
    Q_PROPERTY(int subtitleId READ subtitleId WRITE setSubtitleId NOTIFY subtitleIdChanged)
    Q_PROPERTY(int audioId READ audioId WRITE setAudioId NOTIFY audioIdChanged)
    // Altyazı yazı tipi (sistem yazı tipi QML'den verilir).
    Q_PROPERTY(QString subtitleFont READ subtitleFont WRITE setSubtitleFont NOTIFY subtitleFontChanged)
    // Dosya açıldı ve ilk kare hazır.
    Q_PROPERTY(bool loaded READ loaded NOTIFY loadedChanged)
    // Sona gelindi (keep-open: son kare ekranda kalır).
    Q_PROPERTY(bool ended READ ended NOTIFY endedChanged)
    // Açılamadıysa mpv'nin hata metni; yoksa boş.
    Q_PROPERTY(QString error READ error NOTIFY errorChanged)
    // MPRIS (Plasma medya denetimleri) için başlık ve kapak (küçük resim adresi).
    Q_PROPERTY(QString mediaTitle READ mediaTitle WRITE setMediaTitle NOTIFY mediaTitleChanged)
    Q_PROPERTY(QString artUrl READ artUrl WRITE setArtUrl NOTIFY artUrlChanged)
    // 360° (eşdörtgen) kaynak: görüntü v360 süzgeciyle perspektife çevrilir; look()/zoomView()
    // ile etrafa bakılır. Kaynaktan önce ayarlanmalı.
    Q_PROPERTY(bool sphere READ sphere WRITE setSphere NOTIFY sphereChanged)

public:
    explicit MpvItem(QQuickItem* parent = nullptr);
    ~MpvItem() override;

    Renderer* createRenderer() const override;

    QString source() const { return source_; }
    void setSource(const QString& source);
    bool paused() const { return paused_; }
    void setPaused(bool paused);
    double position() const { return position_; }
    double duration() const { return duration_; }
    int volume() const { return volume_; }
    void setVolume(int volume);
    bool muted() const { return muted_; }
    void setMuted(bool muted);
    double speed() const { return speed_; }
    void setSpeed(double speed);
    QJsonArray tracks() const { return tracks_; }
    int subtitleId() const { return subtitleId_; }
    void setSubtitleId(int id);
    int audioId() const { return audioId_; }
    void setAudioId(int id);
    QString subtitleFont() const { return subtitleFont_; }
    void setSubtitleFont(const QString& family);
    bool loaded() const { return loaded_; }
    bool ended() const { return ended_; }
    QString error() const { return error_; }
    QString mediaTitle() const { return mediaTitle_; }
    void setMediaTitle(const QString& title);
    QString artUrl() const { return artUrl_; }
    void setArtUrl(const QString& url);
    bool sphere() const { return sphere_; }
    void setSphere(bool sphere);

    // 360°: bakış yönünü derece olarak değiştirir (sağa/yukarı pozitif).
    Q_INVOKABLE void look(double dyaw, double dpitch);
    // 360°: görüş alanını çarpanla daraltır/genişletir (yakınlaştırma).
    Q_INVOKABLE void zoomView(double factor);

    // Saniye; `relative` ise şimdiki konuma eklenir. Hızlı (anahtar kareye) atlar.
    Q_INVOKABLE void seek(double seconds, bool relative = false);
    Q_INVOKABLE void togglePause();
    // Altyazı dosyası ekleyip seçer (yerel yol ya da file:// adresi).
    Q_INVOKABLE void addSubtitle(const QString& source);
    // Altyazının alt kenardan uzaklığı (öğe pikseli); denetim çubuğu görünürken altyazı üstte kalsın.
    Q_INVOKABLE void setSubtitleMargin(double pixels);

Q_SIGNALS:
    void sourceChanged();
    void pausedChanged();
    void positionChanged();
    void durationChanged();
    void volumeChanged();
    void mutedChanged();
    void speedChanged();
    void tracksChanged();
    void subtitleIdChanged();
    void audioIdChanged();
    void subtitleFontChanged();
    void loadedChanged();
    void endedChanged();
    void errorChanged();
    void mediaTitleChanged();
    void artUrlChanged();
    void sphereChanged();
    // Atlama tamamlandı (MPRIS Seeked).
    void seeked();
    // Medya tuşları / Plasma: sonraki ya da önceki öğe istendi (QML görüntüleyiciyi gezdirir).
    void nextRequested();
    void previousRequested();

private Q_SLOTS:
    void processEvents();
    // Çizim bağlamı hazır: bekleyen dosya yüklenir (mpv'nin video çıkışı bağlamdan önce açılamaz).
    void renderReady();

private:
    void setLoaded(bool loaded);
    void setEnded(bool ended);
    void setError(const QString& error);
    void command(std::initializer_list<QByteArray> args);

    std::shared_ptr<MpvShared> shared_;
    QString source_;
    bool paused_ = false;
    double position_ = 0;
    double duration_ = 0;
    int volume_ = 100;
    bool muted_ = false;
    double speed_ = 1;
    QJsonArray tracks_;
    int subtitleId_ = 0;
    int audioId_ = 0;
    QString subtitleFont_;
    bool loaded_ = false;
    bool ended_ = false;
    QString error_;
    QString mediaTitle_;
    QString artUrl_;
    bool renderReady_ = false;
    bool sphere_ = false;
    double yaw_ = 0;
    double pitch_ = 0;
    double hfov_ = 100;
    void load();
    void applyView();
};

// QML'e `org.roasd.RoGallery.Player 1.0` olarak kaydeder (motor yüklenmeden önce çağrılır).
void register_player_types();

} // namespace ro_gui
