#pragma once
#include <QDateTime>
#include <QString>

// JPEG EXIF DateTimeOriginal/DateTime okuma (bağımlılık gerektirmez).
// Okunamazsa dosyanın değişiklik zamanını döndürür.
QDateTime exifDate(const QString& filePath);

// Yalnız EXIF tarihi; bulunamazsa geçersiz QDateTime döndürür (değişiklik zamanına düşmez).
QDateTime exifDateOnly(const QString& filePath);