#pragma once
// Rust'ın çağırdığı ince Qt kabuğu. Mantık Rust'tadır; burada yalnızca Qt'nin yetkili olduğu
// iki iş vardır: görsel boyutu (QImageReader) ve ro-gallery.ini okuma/yazma (QSettings).

#include "rust/cxx.h"

namespace ro {

struct ImageSize;
struct SettingsData;

// QCoreApplication'ı bir kez oluşturur (eklentilerin yüklenmesi için gerekir).
void init_qt();

// QImageReader ile (otomatik döndürme açık) boyut; okunamazsa 0x0 döner.
ImageSize image_size(rust::Str path);

// QSettings(IniFormat) ile okur; src/settings.cpp ile aynı anahtarlar ve varsayılanlar.
SettingsData read_settings(rust::Str path);

// Ayarları QSettings ile yeniden yazar (clear, setValue, sync). Başarıda true döner.
bool write_settings(rust::Str path, const SettingsData& data);

} // namespace ro
