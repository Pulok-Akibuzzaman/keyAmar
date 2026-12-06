cmake_minimum_required(VERSION 3.16)
project(fcitx5-banglakey VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Fcitx5Core REQUIRED)
include(Fcitx5Utils)

set(RUST_LIB "${CMAKE_CURRENT_SOURCE_DIR}/../../target/release/libbanglakey_fcitx5.a"
    CACHE FILEPATH "Path to compiled libbanglakey_fcitx5.a")

add_library(banglakey MODULE
    ../../crates/banglakey-linux-fcitx5/cpp/fcitx5_shim.cpp
)
target_include_directories(banglakey PRIVATE
    ../../crates/banglakey-linux-fcitx5/cpp
)
target_link_libraries(banglakey PRIVATE
    Fcitx5::Core
    "${RUST_LIB}"
    pthread
    dl
    m
)
set_target_properties(banglakey PROPERTIES PREFIX "")

install(TARGETS banglakey DESTINATION "${FCITX_INSTALL_ADDONDIR}")

configure_file(
    "${CMAKE_CURRENT_SOURCE_DIR}/banglakey.conf.in"
    "${CMAKE_CURRENT_BINARY_DIR}/banglakey.conf"
    @ONLY
)
install(FILES "${CMAKE_CURRENT_BINARY_DIR}/banglakey.conf"
    DESTINATION "${FCITX_INSTALL_PKGDATADIR}/addon"
)
install(FILES "${CMAKE_CURRENT_SOURCE_DIR}/banglakey-addon.conf"
    DESTINATION "${FCITX_INSTALL_PKGDATADIR}/inputmethod"
    RENAME "banglakey.conf"
)
