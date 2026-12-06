Name:           banglakey
Version:        0.1.0
Release:        1%{?dist}
Summary:        100% offline, privacy-first Bangla keyboard suite for IBus and Fcitx5
License:        MIT OR Apache-2.0
URL:            https://github.com/Pulok-Akibuzzaman/keyMy
Source0:        %{url}/archive/v%{version}/keyMy-%{version}.tar.gz

BuildRequires:  cargo >= 1.80
BuildRequires:  rust >= 1.80
BuildRequires:  cmake
BuildRequires:  gcc-c++
BuildRequires:  fcitx5-devel
Requires:       ibus

%description
BanglaKey is an offline, zero-telemetry Bangla (Bengali) keyboard suite supporting
Avro Phonetic, Bijoy Classic, Probhat, and National (Jatiya) layouts.

%prep
%autosetup -n keyMy-%{version}

%build
cargo build --release --locked -p banglakey-linux-ibus -p banglakey-linux-fcitx5
cmake -S linux/fcitx5 -B build-fcitx5 -DCMAKE_INSTALL_PREFIX=%{_prefix}
cmake --build build-fcitx5 %{?_smp_mflags}

%install
install -Dm755 target/release/banglakey-ibus %{buildroot}%{_libexecdir}/banglakey-ibus
install -Dm644 linux/ibus/banglakey.xml %{buildroot}%{_datadir}/ibus/component/banglakey.xml
install -Dm644 linux/banglakey-settings.desktop %{buildroot}%{_datadir}/applications/banglakey-settings.desktop
DESTDIR=%{buildroot} cmake --install build-fcitx5

%files
%license LICENSE-MIT LICENSE-APACHE
%doc README.md PRIVACY.md
%{_libexecdir}/banglakey-ibus
%{_datadir}/ibus/component/banglakey.xml
%{_datadir}/applications/banglakey-settings.desktop
%{_libdir}/fcitx5/banglakey.so
%{_datadir}/fcitx5/addon/banglakey.conf
%{_datadir}/fcitx5/inputmethod/banglakey.conf
