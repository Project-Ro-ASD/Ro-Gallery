%global debug_package %{nil}

Name:           ro-gallery
Version:        0.5.0
Release:        1%{?dist}
Summary:        Local photo and video library and viewer for Ro-ASD
# ro-gallery: GPL-3.0-or-later. Bundled Rust crates (see LICENSE.dependencies):
# MIT OR Apache-2.0, MIT OR Zlib OR Apache-2.0, 0BSD OR MIT OR Apache-2.0, MIT, Zlib.
License:        GPL-3.0-or-later AND MIT AND Zlib AND (MIT OR Apache-2.0) AND (MIT OR Zlib OR Apache-2.0) AND (0BSD OR MIT OR Apache-2.0)
URL:            https://github.com/Project-Ro-ASD/Ro-Gallery
Source0:        %{name}-%{version}.tar.gz
# cargo vendor --locked --versioned-dirs (tools/build-rpm). The build runs offline.
Source1:        %{name}-%{version}-vendor.tar.xz

ExclusiveArch:  %{rust_arches}

BuildRequires:  cargo-rpm-macros >= 26
BuildRequires:  rust >= 1.88
BuildRequires:  gcc-c++
BuildRequires:  pkgconf-pkg-config
BuildRequires:  qt6-qtbase-devel
BuildRequires:  qt6-qtdeclarative-devel
# Video: libmpv for playback, FFmpeg for metadata and thumbnails. pkgconfig() names so that
# Fedora's ffmpeg-free and RPM Fusion's ffmpeg both satisfy them (same sonames at run time).
BuildRequires:  pkgconfig(mpv)
BuildRequires:  pkgconfig(libavformat)
BuildRequires:  pkgconfig(libavcodec)
BuildRequires:  pkgconfig(libavutil)
BuildRequires:  pkgconfig(libswscale)
# %%check: the recorded parity cases read WebP and TIFF sizes through this plugin.
BuildRequires:  qt6-qtimageformats
BuildRequires:  python3
BuildRequires:  desktop-file-utils
BuildRequires:  appstream

# QML modules are loaded at run time, so RPM cannot detect them.
Requires:       ro-theme >= 2.0.3
Requires:       kf6-kirigami
Requires:       kf6-qqc2-desktop-style
Requires:       qt6-qtdeclarative
Requires:       qt6-qtimageformats
Requires:       qt6-qtsvg

%description
Ro-Gallery is a native photo and video library and viewer for Ro-ASD,
written in Rust with a Qt Quick and Kirigami interface. It supports local
folders, date grouping, search, favorites, zoom and pan. Videos play with
libmpv: subtitles (embedded and sidecar files), audio tracks, playback
speed, full screen and Plasma media controls (MPRIS). Live photos (iPhone
Live Photos, Android motion photos) and 360-degree photos and videos open
in their own views.

%prep
%autosetup -a1
%cargo_prep -v vendor

%build
export RO_GALLERY_VERSION=%{version}
%cargo_build
%{cargo_license_summary}
%{cargo_license} > LICENSE.dependencies
%cargo_vendor_manifest

%install
install -Dpm0755 target/rpm/ro-gallery %{buildroot}%{_bindir}/ro-gallery
install -Dpm0644 ro-gallery.desktop %{buildroot}%{_datadir}/applications/ro-gallery.desktop
install -Dpm0644 assets/ro-gallery.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/ro-gallery.svg
install -Dpm0644 data/org.roasd.RoGallery.metainfo.xml %{buildroot}%{_metainfodir}/org.roasd.RoGallery.metainfo.xml

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/ro-gallery.desktop
appstreamcli validate --no-net %{buildroot}%{_metainfodir}/org.roasd.RoGallery.metainfo.xml
export RO_GALLERY_VERSION=%{version}
%cargo_test
test "$(%{buildroot}%{_bindir}/ro-gallery --version)" = "ro-gallery %{version}"
# Recorded behaviour of the original application (rust/app-cases).
python3 tests/parity/replay.py %{buildroot}%{_bindir}/ro-gallery

%files
%license LICENSE LICENSE.dependencies cargo-vendor.txt
%doc README.md
%{_bindir}/ro-gallery
%{_datadir}/applications/ro-gallery.desktop
%{_datadir}/icons/hicolor/scalable/apps/ro-gallery.svg
%{_metainfodir}/org.roasd.RoGallery.metainfo.xml
