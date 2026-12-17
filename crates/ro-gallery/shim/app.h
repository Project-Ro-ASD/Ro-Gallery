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
    AppHost(const rust::Vec<rust::String>& args, rust::Str version, rust::Str display_name, bool unique);
    ~AppHost();
    std::int32_t exec();
    // Başka bir örnek zaten çalışıyordu ve öne getirildi: bu süreç arayüz açmadan çıkar.
    bool is_secondary() const { return secondary_; }

private:
    int argc_ = 0;
    std::vector<QByteArray> storage_;
    std::vector<char*> argv_;
    std::unique_ptr<QApplication> app_;
    bool secondary_ = false;
};

std::unique_ptr<AppHost> create_app(const rust::Vec<rust::String>& args, rust::Str version, rust::Str display_name,
                                    bool unique);

// glibc'nin boştaki yığın belleğini işletim sistemine geri verir (küçük resim işçileri bittikten sonra).
void trim_memory();

} // namespace ro_gui
