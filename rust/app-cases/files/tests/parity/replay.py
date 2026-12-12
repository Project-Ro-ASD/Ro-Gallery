#!/usr/bin/env python3
"""Kayıtlı eşlik vakalarını (rust/app-cases) verilen ikiliyle yeniden oynatır.

Rust Anything gerektirmez; CI'da ve RPM %check aşamasında ağsız çalışır.
Kayıt almak ve kaydı güncellemek için Rust Anything kullanılır (bkz. README.md).

Her vaka için:
  - rust/app-cases/files/ içeriği taze bir geçici klasöre kopyalanır (Rust Anything --fresh),
  - komut o klasörde `bash tests/parity/run.sh İKİLİ argümanlar...` olarak çalıştırılır,
  - çıkış kodu, stdout ve stderr kayıtla birebir karşılaştırılır ([CWD] = geçici klasör),
  - VAKA.out/ varsa oradaki her dosya sandıktaki karşılığıyla birebir karşılaştırılır.

Arayüzü açan "interrupted" vakalar (argümansız çalıştırma) atlanır; arayüz smoke testi
tests/smoke.py ile ayrıca doğrulanır.

Kullanım: python3 tests/parity/replay.py İKİLİ [VAKA_ADI...]
"""
import difflib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
CASES = REPO / "rust" / "app-cases"


def show_diff(label, expected, actual):
    lines = difflib.unified_diff(
        expected.splitlines(keepends=True), actual.splitlines(keepends=True),
        f"kayıt/{label}", f"çıktı/{label}", n=2)
    sys.stdout.writelines(list(lines)[:40])
    print()


def read(path):
    return path.read_text(encoding="utf-8") if path.exists() else ""


def run_case(binary, name, timeout):
    case = tomllib.loads((CASES / f"{name}.toml").read_text(encoding="utf-8"))
    if case.get("status") == "interrupted":
        return "atlandı"
    with tempfile.TemporaryDirectory(prefix="ro-gallery-replay-") as tmp:
        cwd = Path(tmp)
        shutil.copytree(CASES / "files", cwd, dirs_exist_ok=True, symlinks=True)
        proc = subprocess.run(
            ["bash", "tests/parity/run.sh", binary, *case.get("args", [])],
            cwd=cwd, capture_output=True, timeout=timeout, stdin=subprocess.DEVNULL)

        def norm(data):
            text = data.decode("utf-8", errors="replace").replace("\r\n", "\n")
            for root in {os.path.realpath(tmp), tmp}:
                text = text.replace(root, "[CWD]")
            return text

        problems = []
        want_code = case.get("status", {}).get("code", 0)
        if proc.returncode != want_code:
            problems.append(f"çıkış kodu {proc.returncode}, kayıtta {want_code}")
        for stream, data in (("stdout", proc.stdout), ("stderr", proc.stderr)):
            expected = read(CASES / f"{name}.{stream}")
            actual = norm(data)
            if actual != expected:
                problems.append(stream)
                show_diff(f"{name}.{stream}", expected, actual)
        out_dir = CASES / f"{name}.out"
        if out_dir.is_dir():
            for want in sorted(p for p in out_dir.rglob("*") if p.is_file()):
                rel = want.relative_to(out_dir)
                got = cwd / rel
                if not got.is_file():
                    problems.append(f"{rel} yazılmadı")
                elif got.read_bytes() != want.read_bytes():
                    problems.append(f"{rel} farklı")
                    show_diff(f"{name}.out/{rel}", want.read_text(encoding="utf-8", errors="replace"),
                              got.read_text(encoding="utf-8", errors="replace"))
        return "; ".join(problems) or "geçti"


def main():
    if len(sys.argv) < 2:
        raise SystemExit("kullanım: replay.py İKİLİ [VAKA_ADI...]")
    binary = str(Path(sys.argv[1]).resolve())
    meta = json.loads((CASES / "rust-anything.json").read_text(encoding="utf-8"))
    timeout = meta.get("timeout_secs", 30)
    names = sys.argv[2:] or sorted(p.stem for p in CASES.glob("*.toml"))
    passed = skipped = 0
    failed = []
    for name in names:
        result = run_case(binary, name, timeout)
        if result == "geçti":
            passed += 1
        elif result == "atlandı":
            skipped += 1
        else:
            failed.append(name)
            print(f"BAŞARISIZ {name}: {result}")
    print(f"Eşlik kaydı: {passed} geçti, {len(failed)} başarısız, {skipped} atlandı (arayüz)")
    if failed or passed == 0:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
