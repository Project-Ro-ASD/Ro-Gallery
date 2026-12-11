"""Eşlik kaydı için örnek fotoğraf setini üretir (kişisel fotoğraf içermez).

Çalıştırma: python3 tests/parity/make-fixtures.py
Çıktı: tests/parity/fixtures/ (repoya eklenir; yeniden üretmek gerekmez).
Tarih kaynağı EXIF olmayan dosyaların değişiklik zamanını run.sh sabitler.
"""
import io
import shutil
import struct
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent / "fixtures"


def exif_block(big_endian=False, datetime=None, original=None, digitized=None,
               orientation=None):
    """Elle EXIF (APP1 yükü) kurar: IFD0 + isteğe bağlı Exif alt IFD."""
    e = ">" if big_endian else "<"
    ifd0, sub = [], []
    if orientation is not None:
        ifd0.append((0x0112, 3, 1, orientation))
    if datetime is not None:
        ifd0.append((0x0132, 2, 20, datetime))
    if original is not None:
        sub.append((0x9003, 2, 20, original))
    if digitized is not None:
        sub.append((0x9004, 2, 20, digitized))
    if sub:
        ifd0.append((0x8769, 4, 1, None))
    ifd0.sort(key=lambda t: t[0])

    def ifd_size(entries):
        return 2 + 12 * len(entries) + 4

    ifd0_off = 8
    sub_off = ifd0_off + ifd_size(ifd0)
    data_off = sub_off + (ifd_size(sub) if sub else 0)
    blobs = bytearray()

    def build(entries, next_sub=None):
        nonlocal blobs
        out = struct.pack(e + "H", len(entries))
        for tag, typ, count, value in entries:
            if tag == 0x8769:
                out += struct.pack(e + "HHII", tag, typ, count, sub_off)
            elif typ == 3:
                out += struct.pack(e + "HHIH2x", tag, typ, count, value)
            else:
                text = value.encode("ascii") + b"\0"
                out += struct.pack(e + "HHII", tag, typ, len(text), data_off + len(blobs))
                blobs += text
        return out + struct.pack(e + "I", 0)

    head = (b"MM" if big_endian else b"II") + struct.pack(e + "HI", 42, ifd0_off)
    tiff = head + build(ifd0)
    if sub:
        tiff += build(sub)
    tiff += bytes(blobs)
    return b"Exif\0\0" + tiff


def jpeg(path, size, color, **exif):
    buf = io.BytesIO()
    Image.new("RGB", size, color).save(buf, "JPEG", quality=80)
    data = buf.getvalue()
    if exif:
        payload = exif_block(**exif)
        app1 = b"\xff\xe1" + struct.pack(">H", len(payload) + 2) + payload
        data = data[:2] + app1 + data[2:]
    write(path, data)


def image(path, size, color, fmt):
    buf = io.BytesIO()
    mode = "P" if fmt == "GIF" else "RGB"
    Image.new(mode, size, color if mode == "RGB" else 1).save(buf, fmt)
    write(path, buf.getvalue())


def write(path, data):
    target = ROOT / path
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(data)


def main():
    if ROOT.exists():
        shutil.rmtree(ROOT)
    a = "kok-a/"
    b = "kok-b/"
    jpeg(a + "2024-yaz/plaj.jpg", (400, 300), (30, 120, 200), original="2024:07:15 10:00:00")
    jpeg(a + "2024-yaz/aksam.jpg", (400, 300), (200, 90, 40), big_endian=True,
         datetime="2025:01:02 09:00:00", original="2024:07:15 20:30:00")
    jpeg(a + "2024-yaz/ayni-an-b.jpg", (320, 240), (10, 10, 10), original="2024:07:15 10:00:00")
    jpeg(a + "2024-yaz/ayni-an-a.jpg", (320, 240), (90, 90, 90), original="2024:07:15 10:00:00")
    jpeg(a + "dijital.jpg", (300, 300), (0, 160, 90), digitized="2023:03:01 08:00:00")
    jpeg(a + "gecersiz-tarih.jpg", (300, 200), (160, 0, 90), original="0000:00:00 00:00:00")
    jpeg(a + "exifsiz.jpg", (300, 200), (220, 220, 0))
    jpeg(a + "dondurulmus.jpg", (300, 200), (0, 90, 160), orientation=6,
         original="2022:12:31 23:59:59")
    jpeg(a + "BUYUK.JPG", (200, 150), (120, 0, 0), datetime="2021:05:05 05:05:05")
    image(a + "panorama.png", (1000, 400), (40, 140, 180), "PNG")
    image(a + "Screenshot_20240101.png", (320, 200), (250, 250, 250), "PNG")
    image(a + "ekran görüntüsü 1.png", (320, 200), (200, 200, 250), "PNG")
    image(a + "derin/ic/ic2/kare.webp", (100, 100), (70, 20, 120), "WEBP")
    image(a + "tek-piksel.gif", (1, 1), None, "GIF")
    write(a + "bozuk.jpg", b"\xff\xd8\xff\xe0bozuk-veri" * 4)
    write(a + "notlar.txt", "fotoğraf değil\n".encode())
    jpeg(a + ".gizli/sakli.jpg", (50, 50), (0, 0, 0), original="2020:01:01 00:00:00")
    jpeg(a + ".gizli-dosya.jpg", (50, 50), (0, 0, 0), original="2020:01:01 00:00:00")
    jpeg(b + "fotoğraf ç.jpg", (400, 300), (210, 150, 60), original="2024:07:20 12:00:00")
    image(b + "alt/2019.bmp", (64, 48), (10, 200, 10), "BMP")
    jpeg(b + "dikey.jpg", (300, 900), (60, 60, 160), original="2020:02:29 12:00:00")


if __name__ == "__main__":
    main()
