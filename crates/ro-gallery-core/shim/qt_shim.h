#pragma once
// Rust'ın çağırdığı ince Qt kabuğu. Mantık Rust'tadır; burada yalnızca Qt'nin yetkili olduğu
// iki iş vardır: görsel boyutu (QImageReader) ve ro-gallery.ini okuma/yazma (QSettings).

#include "rust/cxx.h"

#include <QImage>
#include <cstdint>
#include <memory>

namespace ro {

struct ImageSize;
struct SettingsData;
struct WindowRect;

// QImageReader'ın okuduğu, küçültülmüş ve yönlendirmesi uygulanmış görsel (küçük resim üretimi için).
class ThumbImage
{
public:
    explicit ThumbImage(QImage image)
        : image_(std::move(image))
    {
    }
    int width() const { return image_.width(); }
    int height() const { return image_.height(); }
    // RGBA8888 (alfa çarpılmamış) satır satır, satır arası dolgu yok.
    rust::Slice<const std::uint8_t> rgba() const;

private:
    QImage image_;
};

// QCoreApplication'ı bir kez oluşturur (eklentilerin yüklenmesi için gerekir).
void init_qt();

// QImageReader ile (otomatik döndürme açık) boyut; okunamazsa 0x0 döner.
ImageSize image_size(rust::Str path);

// QSettings(IniFormat) ile okur; src/settings.cpp ile aynı anahtarlar ve varsayılanlar.
SettingsData read_settings(rust::Str path);

// Ayarları QSettings ile yeniden yazar (clear, setValue, sync). Başarıda true döner.
bool write_settings(rust::Str path, const SettingsData& data);

// Yönlendirmesi (EXIF) uygulanmış boyut; okunamazsa 0x0. Tarama boyutundan ayrıdır (parity kaydı
// yönlendirmeyi boyuta yansıtmaz); görüntüleyici gerçek görünen boyutu bundan alır.
ImageSize oriented_size(rust::Str path);

// Görseli en uzun kenarı en çok `max_side` olacak biçimde (büyütmeden) okur; QImageReader
// ölçekli çözmeyi kullanır. Okunamazsa boş işaretçi döner.
std::unique_ptr<ThumbImage> load_scaled(rust::Str path, std::int32_t max_side);

// write_settings gibi, ama `clear()` çağırmaz: pencere geometrisi gibi diğer anahtarlar korunur.
bool update_settings(rust::Str path, const SettingsData& data);

// window/geometry anahtarı bir QRect'tir; eski sürümlerin QByteArray değeri geçersiz sayılır.
WindowRect read_window_rect(rust::Str path);
bool write_window_rect(rust::Str path, std::int32_t x, std::int32_t y, std::int32_t w, std::int32_t h);

// Kullanıcı ayar dosyasının yolu (QSettings IniFormat, UserScope, "Ro-ASD", "ro-gallery").
rust::String default_settings_path();

} // namespace ro
