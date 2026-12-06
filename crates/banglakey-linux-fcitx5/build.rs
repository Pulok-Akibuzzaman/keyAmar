//! Build script for Fcitx5 C++ shim visibility.
//! By default Cargo builds `libbanglakey_fcitx5.a` + `.so` pure-Rust FFI library,
//! and `linux/fcitx5/CMakeLists.txt` links it into the native Fcitx5 addon module.

fn main() {
    println!("cargo:rerun-if-changed=cpp/fcitx5_shim.hpp");
    println!("cargo:rerun-if-changed=cpp/fcitx5_shim.cpp");
    println!("cargo:rerun-if-env-changed=FCITX5_BUILD_SHIM");
}
