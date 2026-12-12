"""Canlı fotoğraf ve 360° örnekleri üretir (kişisel içerik yok). PIL ve ffmpeg gerekir.

Çalıştırma: python3 tests/parity/make-live-fixtures.py
Çıktı: tests/parity/fixtures/kok-c/ (repoya eklenir; yeniden üretmek gerekmez).

  IMG_0001.jpg + IMG_0001.MOV   Apple Live Photo çifti (1,5 sn video): fotoğraf canlı, video gizli
  IMG_0002.jpg + IMG_0002.MOV   aynı ad ama 8 sn video: çift değil, ikisi de görünür
  PXL_hareketli.MP.jpg          Android Motion Photo: XMP (MotionPhoto, Item:Length) + sona eklenmiş MP4
  kure.jpg                      360° fotoğraf: XMP GPano:ProjectionType=equirectangular (2:1)

Ayrı bir kök (kok-c) olduğundan run.sh'in kok-a ve kok-b dosyalarına verdiği zamanlar kaymaz.
"""
import io
import importlib.util
import struct
import subprocess
import tempfile
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
ROOT = HERE / "fixtures" / "kok-c"

# make-fixtures.py'deki EXIF kurucusu yeniden kullanılır.
_spec = importlib.util.spec_from_file_location("make_fixtures", HERE / "make-fixtures.py")
_mf = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_mf)


def jpeg_bytes(size, color, original=None, xmp=None):
    buf = io.BytesIO()
    Image.new("RGB", size, color).save(buf, "JPEG", quality=80)
    data = buf.getvalue()
    segments = b""
    if original:
        payload = _mf.exif_block(original=original)
        segments += b"\xff\xe1" + struct.pack(">H", len(payload) + 2) + payload
    if xmp:
        payload = b"http://ns.adobe.com/xap/1.0/\x00" + xmp.encode()
        segments += b"\xff\xe1" + struct.pack(">H", len(payload) + 2) + payload
    return data[:2] + segments + data[2:]


def video(path, seconds, fmt):
    subprocess.run(
        ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi",
         "-i", f"testsrc2=size=160x120:rate=10:duration={seconds}", "-c:v", "mpeg4", "-q:v", "12",
         "-an", "-fflags", "+bitexact", "-f", fmt, str(path)],
        check=True)


def main():
    ROOT.mkdir(parents=True, exist_ok=True)
    (ROOT / "IMG_0001.jpg").write_bytes(jpeg_bytes((160, 120), (200, 120, 40), "2024:08:01 18:00:00"))
    video(ROOT / "IMG_0001.MOV", 1.5, "mov")
    (ROOT / "IMG_0002.jpg").write_bytes(jpeg_bytes((160, 120), (40, 120, 200), "2024:08:02 09:00:00"))
    video(ROOT / "IMG_0002.MOV", 8, "mov")

    with tempfile.TemporaryDirectory() as tmp:
        clip = Path(tmp) / "hareket.mp4"
        video(clip, 1, "mp4")
        mp4 = clip.read_bytes()
    xmp = ('<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">'
           '<rdf:Description xmlns:GCamera="http://ns.google.com/photos/1.0/camera/" '
           'xmlns:Container="http://ns.google.com/photos/1.0/container/" '
           'xmlns:Item="http://ns.google.com/photos/1.0/container/item/" '
           'GCamera:MotionPhoto="1" GCamera:MotionPhotoVersion="1" GCamera:MotionPhotoPresentationTimestampUs="0">'
           '<Container:Directory><rdf:Seq>'
           '<rdf:li rdf:parseType="Resource"><Container:Item Item:Mime="image/jpeg" Item:Semantic="Primary" '
           'Item:Length="0" Item:Padding="0"/></rdf:li>'
           f'<rdf:li rdf:parseType="Resource"><Container:Item Item:Mime="video/mp4" Item:Semantic="MotionPhoto" '
           f'Item:Length="{len(mp4)}" Item:Padding="0"/></rdf:li>'
           '</rdf:Seq></Container:Directory></rdf:Description></rdf:RDF></x:xmpmeta>')
    still = jpeg_bytes((160, 120), (60, 160, 90), "2024:08:03 12:30:00", xmp)
    (ROOT / "PXL_hareketli.MP.jpg").write_bytes(still + mp4)

    sphere = ('<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">'
              '<rdf:Description xmlns:GPano="http://ns.google.com/photos/1.0/panorama/" '
              'GPano:ProjectionType="equirectangular" GPano:UsePanoramaViewer="True" '
              'GPano:FullPanoWidthPixels="400" GPano:FullPanoHeightPixels="200"/></rdf:RDF></x:xmpmeta>')
    img = Image.new("RGB", (400, 200), (20, 60, 120))
    for x in range(0, 400, 50):  # dikey şeritler: 360° görünümde dönüş görünür
        img.paste((240, 200, 40) if (x // 50) % 2 else (20, 120, 200), (x, 0, x + 25, 200))
    buf = io.BytesIO()
    img.save(buf, "JPEG", quality=80)
    data = buf.getvalue()
    payload = b"http://ns.adobe.com/xap/1.0/\x00" + sphere.encode()
    (ROOT / "kure.jpg").write_bytes(data[:2] + b"\xff\xe1" + struct.pack(">H", len(payload) + 2) + payload + data[2:])
    for p in sorted(ROOT.iterdir()):
        print(p.name, p.stat().st_size)


if __name__ == "__main__":
    main()
