#pragma once

// Arayüzsüz eşlik (parity) komutları. Rust taşımasında çekirdeğin aynı davrandığını
// kanıtlamak için kayıt alınır (bkz. tests/parity/README.md).
//
//   ro-gallery --dump-library [--settings INI] [--search METİN]... KÖK...
//   ro-gallery --dump-settings GİRİŞ.ini ÇIKIŞ.ini
//   ro-gallery --exif-date DOSYA...
//   ro-gallery --is-image AD...
//
// argv bu komutlardan birini içermiyorsa -1 döndürür; aksi halde çıkış kodunu döndürür.
int runParityCli(int argc, char** argv);
