#!/usr/bin/env bash
# Eşlik kaydı için küçük örnek videolar üretir (kişisel içerik yok). ffmpeg gerekir (Fedora: ffmpeg-free).
# Çıktı: tests/parity/fixtures/kok-b/klipler/ (repoya eklenir; yeniden üretmek gerekmez).
#
#   yatay.webm  VP9 160x90, 1 sn, Opus ses, creation_time 2024-07-20 09:15 UTC
#   dikey.mp4   MPEG-4 Part 2 160x90, 90° döndürme etiketi (görüntü 90x160), creation_time 2023-05-01 08:30 UTC
#   bozuk.mkv   açılamayan dosya (0x0, tarih değişiklik zamanından)
#
# Klasör kok-b'de sıralamada en sondadır: run.sh'in diğer dosyalara verdiği değişiklik zamanları kaymaz.
set -euo pipefail
cd "$(dirname "$0")"
OUT=fixtures/kok-b/klipler
mkdir -p "$OUT"
F=(ffmpeg -hide_banner -loglevel error -y)
SRC=(-f lavfi -i testsrc2=size=160x90:rate=10:duration=1)
"${F[@]}" "${SRC[@]}" -f lavfi -i sine=frequency=440:duration=1 \
    -c:v libvpx-vp9 -b:v 40k -c:a libopus -b:a 16k -fflags +bitexact \
    -metadata creation_time=2024-07-20T09:15:00.000000Z "$OUT/yatay.webm"
"${F[@]}" -display_rotation 90 "${SRC[@]}" -c:v mpeg4 -q:v 10 -an -fflags +bitexact \
    -metadata creation_time=2023-05-01T08:30:00.000000Z "$OUT/dikey.mp4"
printf '\x1a\x45\xdf\xa3bozuk-video-verisi' > "$OUT/bozuk.mkv"
ls -la "$OUT"
