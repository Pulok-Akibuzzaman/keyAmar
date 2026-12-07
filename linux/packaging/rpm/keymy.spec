Name:           keymy
Version:        0.1.0
Release:        1%{?dist}
Summary:        100% offline, privacy-first Bangla keyboard suite for IBus and Fcitx5
License:        MIT OR Apache-2.0
URL:            https://github.com/Pulok-Akibuzzaman/keyAmar
Source0:        %{url}/archive/v%{version}/keyAmar-%{version}.tar.gz

BuildRequires:  cargo >= 1.80
BuildRequires:  rust >= 1.80
BuildRequires:  cmake
BuildRequires:  gcc-c++
BuildRequires:  fcitx5-devel

%description
keyAmar is an offline, zero-telemetry Bangla (Bengali) keyboard suite supporting
Avro Phonetic, Bijoy Classic, Unijoy, Probhat, and National (Jatiya) layouts.

%package ibus
Summary:        100% offline Bangla IBus input method engine (keyAmar)
Requires:       ibus
Recommends:     google-noto-sans-bengali-fonts
Recommends:     lohit-bengali-fonts

%description ibus
Pure-Rust IBus input method engine for keyAmar supporting Avro Phonetic,
Bijoy Classic, Unijoy, Probhat, and National (Jatiya) Bangla layouts over
local AF_UNIX D-Bus sockets with zero network access.

%package -n fcitx5-keymy
Summary:        100% offline Bangla Fcitx5 input method addon (keyAmar)
Requires:       fcitx5
Recommends:     google-noto-sans-bengali-fonts
Recommends:     lohit-bengali-fonts

%description -n fcitx5-keymy
Native Fcitx5 C++/Rust addon for keyAmar supporting Avro Phonetic, Bijoy
Classic, Unijoy, Probhat, and National (Jatiya) Bangla layouts.

%prep
%autosetup -n keyAmar-%{version}

%build
cargo build --release --locked -p keymy-linux-ibus -p keymy-linux-fcitx5 -p keymy-linux-island
cmake -S linux/fcitx5 -B build-fcitx5 -DCMAKE_INSTALL_PREFIX=%{_prefix}
cmake --build build-fcitx5 %{?_smp_mflags}

%install
install -Dm755 target/release/keymy-ibus %{buildroot}%{_libexecdir}/keymy-ibus
install -dm755 %{buildroot}%{_bindir}
ln -s %{_libexecdir}/keymy-ibus %{buildroot}%{_bindir}/keymy-ibus

install -dm755 %{buildroot}%{_datadir}/ibus/component
sed "s|/usr/libexec/keymy-ibus|%{_libexecdir}/keymy-ibus|g" \
    linux/ibus/keymy.xml > %{buildroot}%{_datadir}/ibus/component/keymy.xml
chmod 644 %{buildroot}%{_datadir}/ibus/component/keymy.xml

install -dm755 %{buildroot}%{_prefix}/lib/systemd/user
sed "s|/usr/libexec/keymy-ibus|%{_libexecdir}/keymy-ibus|g" \
    linux/ibus/keymy-ibus.service > %{buildroot}%{_prefix}/lib/systemd/user/keymy-ibus.service
chmod 644 %{buildroot}%{_prefix}/lib/systemd/user/keymy-ibus.service

install -Dm644 linux/keymy-settings.desktop %{buildroot}%{_datadir}/applications/keymy-settings.desktop
install -Dm644 assets/keyamar-icon.png %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/keymy.png
install -Dm644 assets/keyamar-icon-64.png %{buildroot}%{_datadir}/icons/hicolor/64x64/apps/keymy.png

DESTDIR=%{buildroot} cmake --install build-fcitx5
install -Dm755 target/release/keymy-island %{buildroot}%{_bindir}/keymy-island
install -Dm644 linux/keymy-island.desktop %{buildroot}%{_datadir}/applications/keymy-island.desktop

%files ibus
%license LICENSE-MIT LICENSE-APACHE
%doc README.md PRIVACY.md
%{_libexecdir}/keymy-ibus
%{_bindir}/keymy-ibus
%{_datadir}/ibus/component/keymy.xml
%{_prefix}/lib/systemd/user/keymy-ibus.service
%{_datadir}/applications/keymy-settings.desktop
%{_datadir}/icons/hicolor/256x256/apps/keymy.png
%{_datadir}/icons/hicolor/64x64/apps/keymy.png

%files -n fcitx5-keymy
%license LICENSE-MIT LICENSE-APACHE
%doc README.md PRIVACY.md
%{_bindir}/keymy-island
%{_datadir}/applications/keymy-island.desktop
%{_libdir}/fcitx5/keymy.so
%{_datadir}/fcitx5/addon/keymy.conf
%{_datadir}/fcitx5/inputmethod/keymy-avro.conf
%{_datadir}/fcitx5/inputmethod/keymy-bijoy.conf
%{_datadir}/fcitx5/inputmethod/keymy-unijoy.conf
%{_datadir}/fcitx5/inputmethod/keymy-probhat.conf
%{_datadir}/fcitx5/inputmethod/keymy-national.conf
%{_datadir}/icons/hicolor/256x256/apps/keymy.png
%{_datadir}/icons/hicolor/64x64/apps/keymy.png
