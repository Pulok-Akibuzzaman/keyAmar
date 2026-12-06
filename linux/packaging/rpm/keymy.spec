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
Requires:       ibus

%description
keyAmar is an offline, zero-telemetry Bangla (Bengali) keyboard suite supporting
Avro Phonetic, Bijoy Classic, Probhat, and National (Jatiya) layouts.

%prep
%autosetup -n keyAmar-%{version}

%build
cargo build --release --locked -p keymy-linux-ibus -p keymy-linux-fcitx5
cmake -S linux/fcitx5 -B build-fcitx5 -DCMAKE_INSTALL_PREFIX=%{_prefix}
cmake --build build-fcitx5 %{?_smp_mflags}

%install
install -Dm755 target/release/keymy-ibus %{buildroot}%{_libexecdir}/keymy-ibus
install -Dm644 linux/ibus/keymy.xml %{buildroot}%{_datadir}/ibus/component/keymy.xml
install -Dm644 linux/keymy-settings.desktop %{buildroot}%{_datadir}/applications/keymy-settings.desktop
DESTDIR=%{buildroot} cmake --install build-fcitx5

%files
%license LICENSE-MIT LICENSE-APACHE
%doc README.md PRIVACY.md
%{_libexecdir}/keymy-ibus
%{_datadir}/ibus/component/keymy.xml
%{_datadir}/applications/keymy-settings.desktop
%{_libdir}/fcitx5/keymy.so
%{_datadir}/fcitx5/addon/keymy.conf
%{_datadir}/fcitx5/inputmethod/keymy.conf
