#pragma once
// FFmpeg ince kabuğu: video üst verisi (boyut, süre, döndürme, çekim tarihi) ve küçük resim
// için tek kare. Oynatma libmpv'dedir (arayüz kasası); ikisi de aynı FFmpeg'i kullandığından
// küçük resmi çıkan her video oynatılabilir de.

#include "ro-gallery-core/shim/qt_shim.h" // ThumbImage
#include "rust/cxx.h"

#include <cstdint>
#include <memory>

namespace ro {

struct VideoInfo;

// Dosyayı açıp en iyi video akışını okur. Açılamazsa `ok == false`.
VideoInfo probe_video(rust::Str path);

// Videonun başından (sürenin ~%10'u, en çok 10 sn) bir kare; en uzun kenarı en çok `max_side`,
// döndürmesi uygulanmış. Çözülemezse boş işaretçi.
std::unique_ptr<ThumbImage> video_frame(rust::Str path, std::int32_t max_side);

} // namespace ro
