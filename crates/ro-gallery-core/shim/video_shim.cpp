#include "ro-gallery-core/shim/video_shim.h"
#include "ro-gallery-core/shim/qt_shim.h"
#include "ro-gallery-core/src/video.rs.h"

#include <QImage>
#include <QTransform>

#include <cmath>
#include <mutex>
#include <string>

extern "C" {
#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libavutil/dict.h>
#include <libavutil/display.h>
#include <libavutil/imgutils.h>
#include <libavutil/spherical.h>
#include <libswscale/swscale.h>
}

namespace ro {

namespace {

void quietLogs()
{
    static std::once_flag once;
    std::call_once(once, [] { av_log_set_level(AV_LOG_QUIET); });
}

struct FormatCloser {
    void operator()(AVFormatContext* f) const { avformat_close_input(&f); }
};
struct CodecFreer {
    void operator()(AVCodecContext* c) const { avcodec_free_context(&c); }
};
struct FrameFreer {
    void operator()(AVFrame* f) const { av_frame_free(&f); }
};
struct PacketFreer {
    void operator()(AVPacket* p) const { av_packet_free(&p); }
};
struct SwsFreer {
    void operator()(SwsContext* s) const { sws_freeContext(s); }
};

using Format = std::unique_ptr<AVFormatContext, FormatCloser>;

// Dosyayı açar ve akış bilgisini okur; en iyi video akışının indisini `stream`e yazar.
Format openVideo(rust::Str path, int& stream)
{
    quietLogs();
    const std::string p(path.data(), path.size());
    AVFormatContext* raw = nullptr;
    if (avformat_open_input(&raw, p.c_str(), nullptr, nullptr) < 0)
        return nullptr;
    Format fmt(raw);
    // Büyük dosyalarda analiz sınırlı tutulur: üst veri çoğunlukla başlıktadır.
    fmt->probesize = 8 * 1024 * 1024;
    fmt->max_analyze_duration = 3 * AV_TIME_BASE;
    if (avformat_find_stream_info(fmt.get(), nullptr) < 0)
        return nullptr;
    stream = av_find_best_stream(fmt.get(), AVMEDIA_TYPE_VIDEO, -1, -1, nullptr, 0);
    if (stream < 0)
        return nullptr;
    // Kapak resmi (mp3/m4a içindeki albüm resmi) video sayılmaz.
    if (fmt->streams[stream]->disposition & AV_DISPOSITION_ATTACHED_PIC)
        return nullptr;
    return fmt;
}

// Görüntülerken uygulanacak saat yönünde döndürme (0, 90, 180, 270).
int rotationOf(const AVStream* st)
{
    const AVPacketSideData* sd = av_packet_side_data_get(st->codecpar->coded_side_data,
                                                         st->codecpar->nb_coded_side_data,
                                                         AV_PKT_DATA_DISPLAYMATRIX);
    if (!sd || sd->size < 9 * sizeof(int32_t))
        return 0;
    double theta = -std::round(av_display_rotation_get(reinterpret_cast<const int32_t*>(sd->data)));
    if (std::isnan(theta))
        return 0;
    theta -= 360 * std::floor(theta / 360 + 0.9 / 360);
    const int r = int(std::lround(theta)) % 360;
    return (r == 90 || r == 180 || r == 270) ? r : 0;
}

std::string tag(const AVDictionary* dict, const char* key)
{
    const AVDictionaryEntry* e = av_dict_get(dict, key, nullptr, 0);
    return e && e->value ? std::string(e->value) : std::string();
}

} // namespace

VideoInfo probe_video(rust::Str path)
{
    VideoInfo info{};
    int index = -1;
    const Format fmt = openVideo(path, index);
    if (!fmt)
        return info;
    const AVStream* st = fmt->streams[index];
    int w = st->codecpar->width;
    int h = st->codecpar->height;
    // Kare olmayan pikseller (anamorfik video) görüntü oranına çevrilir.
    const AVRational sar = av_guess_sample_aspect_ratio(fmt.get(), const_cast<AVStream*>(st), nullptr);
    if (sar.num > 0 && sar.den > 0 && sar.num != sar.den)
        w = int(std::lround(double(w) * sar.num / sar.den));
    info.rotation = rotationOf(st);
    if (info.rotation == 90 || info.rotation == 270)
        std::swap(w, h);
    info.width = w;
    info.height = h;
    if (fmt->duration > 0)
        info.duration_ms = fmt->duration / 1000;
    else if (st->duration > 0)
        info.duration_ms = std::int64_t(double(st->duration) * av_q2d(st->time_base) * 1000);
    // Telefonlar yerel saati QuickTime etiketine yazar; creation_time çoğunlukla UTC'dir.
    std::string created = tag(fmt->metadata, "com.apple.quicktime.creationdate");
    if (created.empty())
        created = tag(fmt->metadata, "creation_time");
    if (created.empty())
        created = tag(st->metadata, "creation_time");
    info.created = rust::String(created);
    info.codec = rust::String(avcodec_get_name(st->codecpar->codec_id));
    // Bu sistemin FFmpeg'inde çözücüsü var mı (ör. ffmpeg-free'de H.265/HEVC yoktur).
    info.decodable = avcodec_find_decoder(st->codecpar->codec_id) != nullptr;
    // 360° video: kapsayıcıdaki küresel izdüşüm (sv3d) eşdörtgense.
    if (const AVPacketSideData* sph = av_packet_side_data_get(st->codecpar->coded_side_data,
                                                              st->codecpar->nb_coded_side_data,
                                                              AV_PKT_DATA_SPHERICAL)) {
        const auto* map = reinterpret_cast<const AVSphericalMapping*>(sph->data);
        info.spherical = sph->size >= sizeof(AVSphericalMapping)
                         && (map->projection == AV_SPHERICAL_EQUIRECTANGULAR
                             || map->projection == AV_SPHERICAL_EQUIRECTANGULAR_TILE);
    }
    info.ok = w > 0 && h > 0;
    return info;
}

std::unique_ptr<ThumbImage> video_frame(rust::Str path, std::int32_t max_side)
{
    int index = -1;
    const Format fmt = openVideo(path, index);
    if (!fmt || max_side <= 0)
        return nullptr;
    AVStream* st = fmt->streams[index];
    const AVCodec* codec = avcodec_find_decoder(st->codecpar->codec_id);
    if (!codec)
        return nullptr;
    std::unique_ptr<AVCodecContext, CodecFreer> ctx(avcodec_alloc_context3(codec));
    if (!ctx || avcodec_parameters_to_context(ctx.get(), st->codecpar) < 0)
        return nullptr;
    ctx->thread_count = 2; // Küçük resim havuzunun her işçisi zaten ayrı bir iş parçacığıdır.
    if (avcodec_open2(ctx.get(), codec, nullptr) < 0)
        return nullptr;

    // Siyah açılış karesinden kaçınmak için sürenin ~%10'u (en çok 10 sn) ilerisi.
    if (fmt->duration > 0) {
        const std::int64_t target = std::min<std::int64_t>(fmt->duration / 10, 10 * AV_TIME_BASE);
        if (av_seek_frame(fmt.get(), -1, target, AVSEEK_FLAG_BACKWARD) >= 0)
            avcodec_flush_buffers(ctx.get());
    }

    std::unique_ptr<AVPacket, PacketFreer> pkt(av_packet_alloc());
    std::unique_ptr<AVFrame, FrameFreer> frame(av_frame_alloc());
    if (!pkt || !frame)
        return nullptr;
    bool got = false;
    // Bozuk dosyada sonsuza dek okumamak için paket sayısı sınırlı.
    for (int packets = 0; !got && packets < 600; ++packets) {
        const int r = av_read_frame(fmt.get(), pkt.get());
        if (r < 0) {
            avcodec_send_packet(ctx.get(), nullptr); // sonu: kodlayıcıda bekleyen kareleri al
        } else if (pkt->stream_index != index) {
            av_packet_unref(pkt.get());
            continue;
        } else {
            avcodec_send_packet(ctx.get(), pkt.get());
            av_packet_unref(pkt.get());
        }
        if (avcodec_receive_frame(ctx.get(), frame.get()) == 0)
            got = true;
        else if (r < 0)
            break;
    }
    if (!got || frame->width <= 0 || frame->height <= 0)
        return nullptr;

    double dispW = frame->width;
    const AVRational sar = frame->sample_aspect_ratio;
    if (sar.num > 0 && sar.den > 0)
        dispW = dispW * sar.num / sar.den;
    const double scale = std::min(1.0, double(max_side) / std::max(dispW, double(frame->height)));
    const int dw = std::max(1, int(std::lround(dispW * scale)));
    const int dh = std::max(1, int(std::lround(frame->height * scale)));

    std::unique_ptr<SwsContext, SwsFreer> sws(sws_getContext(frame->width, frame->height,
                                                             AVPixelFormat(frame->format), dw, dh,
                                                             AV_PIX_FMT_RGBA, SWS_BILINEAR,
                                                             nullptr, nullptr, nullptr));
    if (!sws)
        return nullptr;
    QImage img(dw, dh, QImage::Format_RGBA8888);
    if (img.isNull())
        return nullptr;
    std::uint8_t* dst[4] = {img.bits(), nullptr, nullptr, nullptr};
    const int dstStride[4] = {int(img.bytesPerLine()), 0, 0, 0};
    if (sws_scale(sws.get(), frame->data, frame->linesize, 0, frame->height, dst, dstStride) <= 0)
        return nullptr;

    const int rotation = rotationOf(st);
    if (rotation != 0)
        img = img.transformed(QTransform().rotate(rotation));
    return std::make_unique<ThumbImage>(std::move(img));
}

} // namespace ro
