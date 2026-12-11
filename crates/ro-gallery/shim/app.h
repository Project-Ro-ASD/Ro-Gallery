#pragma once
// QApplication'ı oluşturan ince Qt kabuğu. cxx-qt-lib yalnızca QGuiApplication sağlar; qqc2-desktop-style
// (Ro-Style'ın Quick kontrollerini çizen katman) QStyle ve dolayısıyla QApplication ister.

#include "rust/cxx.h"

#include <QApplication>
#include <QByteArray>
#include <cstdint>
#include <memory>
#include <vector>

namespace ro_gui {

class AppHost
{
public:
    AppHost(const rust::Vec<rust::String>& args, rust::Str version);
    ~AppHost();
    std::int32_t exec();

private:
    int argc_ = 0;
    std::vector<QByteArray> storage_;
    std::vector<char*> argv_;
    std::unique_ptr<QApplication> app_;
};

std::unique_ptr<AppHost> create_app(const rust::Vec<rust::String>& args, rust::Str version);

// glibc'nin boştaki yığın belleğini işletim sistemine geri verir (küçük resim işçileri bittikten sonra).
void trim_memory();

} // namespace ro_gui
