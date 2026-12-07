cmake_minimum_required(VERSION 3.16)
project(fcitx5-keymy VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Fcitx5Core REQUIRED)
include(GNUInstallDirs)
if(NOT DEFINED FCITX_INSTALL_ADDONDIR)
    set(FCITX_INSTALL_ADDONDIR "${CMAKE_INSTALL_LIBDIR}/fcitx5")
endif()
if(NOT DEFINED FCITX_INSTALL_PKGDATADIR)
    set(FCITX_INSTALL_PKGDATADIR "${CMAKE_INSTALL_DATADIR}/fcitx5")
endif()

if(DEFINED ENV{CARGO_TARGET_DIR} AND NOT "$ENV{CARGO_TARGET_DIR}" STREQUAL "")
    set(_DEFAULT_RUST_TARGET_DIR "$ENV{CARGO_TARGET_DIR}")
else()
    set(_DEFAULT_RUST_TARGET_DIR "${CMAKE_CURRENT_SOURCE_DIR}/../../target")
endif()

set(RUST_LIB "${_DEFAULT_RUST_TARGET_DIR}/release/libkeymy_fcitx5.a"
    CACHE FILEPATH "Path to compiled libkeymy_fcitx5.a")

if(NOT EXISTS "${RUST_LIB}")
    message(FATAL_ERROR "Compiled Rust archive not found at ${RUST_LIB}. Run: cargo build --release -p keymy-linux-fcitx5")
endif()

add_library(keymy MODULE
    ../../crates/keymy-linux-fcitx5/cpp/fcitx5_shim.cpp
)
target_include_directories(keymy PRIVATE
    ../../crates/keymy-linux-fcitx5/cpp
)
target_link_libraries(keymy PRIVATE
    Fcitx5::Core
    "${RUST_LIB}"
    pthread
    dl
    m
)
set_target_properties(keymy PROPERTIES PREFIX "")

install(TARGETS keymy DESTINATION "${FCITX_INSTALL_ADDONDIR}")

configure_file(
    "${CMAKE_CURRENT_SOURCE_DIR}/keymy.conf.in"
    "${CMAKE_CURRENT_BINARY_DIR}/keymy.conf"
    @ONLY
)
install(FILES "${CMAKE_CURRENT_BINARY_DIR}/keymy.conf"
    DESTINATION "${FCITX_INSTALL_PKGDATADIR}/addon"
)
install(FILES
    "${CMAKE_CURRENT_SOURCE_DIR}/inputmethod/keymy-avro.conf"
    "${CMAKE_CURRENT_SOURCE_DIR}/inputmethod/keymy-bijoy.conf"
    "${CMAKE_CURRENT_SOURCE_DIR}/inputmethod/keymy-unijoy.conf"
    "${CMAKE_CURRENT_SOURCE_DIR}/inputmethod/keymy-probhat.conf"
    "${CMAKE_CURRENT_SOURCE_DIR}/inputmethod/keymy-national.conf"
    DESTINATION "${FCITX_INSTALL_PKGDATADIR}/inputmethod"
)
