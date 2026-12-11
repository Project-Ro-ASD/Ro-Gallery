#!/usr/bin/env bash
# Eşlik kaydı sarmalayıcısı: ortamı ve örnek dosyaların değişiklik zamanlarını sabitler,
# sonra verilen ikiliyi çalıştırır. Kullanım: tests/parity/run.sh <ikili> <komut> [argümanlar]
set -euo pipefail
BIN="$1"; shift
# Örnekler çalışma klasörüne göre aranır: Rust Anything her vakayı taze bir kopyada (--fresh) çalıştırır.
FIXTURES="$PWD/tests/parity/fixtures"
[[ -d "$FIXTURES" ]] || { echo "run.sh: depo kökünden çalıştırın" >&2; exit 2; }
export TZ=UTC LC_ALL=C.UTF-8 QT_HASH_SEED=0
# EXIF tarihi olmayan dosyalar değişiklik zamanına düşer: her dosyaya sabit, sıraya göre farklı bir zaman ver.
i=0
while IFS= read -r -d '' f; do
    touch -h -d "@$((1686787200 + i * 86400))" "$f"
    i=$((i + 1))
done < <(find "$FIXTURES" -type f -print0 | LC_ALL=C sort -z)
exec "$BIN" "$@"
