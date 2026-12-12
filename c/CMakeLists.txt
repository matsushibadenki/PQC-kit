cmake_minimum_required(VERSION 3.21)
project(PQCKit VERSION 0.1.0 LANGUAGES C)

include(GNUInstallDirs)
include(CMakePackageConfigHelpers)
find_program(CARGO_EXECUTABLE cargo REQUIRED)

if(CMAKE_CROSSCOMPILING)
    message(FATAL_ERROR "Use a native Rust toolchain matching the C/C++ target")
endif()
if(WIN32 AND NOT MSVC)
    message(FATAL_ERROR "On Windows, use the MSVC Rust and C/C++ toolchains")
endif()

set(cargo_target "${CMAKE_CURRENT_BINARY_DIR}/cargo")
set(cargo_release "${cargo_target}/release")
set(library "${CMAKE_SHARED_LIBRARY_PREFIX}pqc_kit_ffi${CMAKE_SHARED_LIBRARY_SUFFIX}")
set(library_path "${cargo_release}/${library}")
set(import_library_path "")
set(library_destination "${CMAKE_INSTALL_LIBDIR}")
if(APPLE)
    set(rustc_args -- "-Clink-arg=-Wl,-install_name,@rpath/${library}")
elseif(CMAKE_SYSTEM_NAME STREQUAL "Linux")
    set(rustc_args -- "-Clink-arg=-Wl,-soname,${library}")
elseif(WIN32)
    enable_language(CXX)
    add_library(pqc_kit_windows_login STATIC windows/credentials.cpp windows/hello.cpp)
    target_include_directories(pqc_kit_windows_login PRIVATE include)
    target_compile_features(pqc_kit_windows_login PRIVATE cxx_std_20)
    target_compile_options(pqc_kit_windows_login PRIVATE /W4)
    install(TARGETS pqc_kit_windows_login ARCHIVE DESTINATION "${CMAKE_INSTALL_LIBDIR}")
    install(FILES include/pqc_kit_windows.h DESTINATION "${CMAKE_INSTALL_INCLUDEDIR}")
    set(library_destination "${CMAKE_INSTALL_BINDIR}")
    set(import_library "pqc_kit_ffi.dll.lib")
    set(import_library_path "${cargo_release}/${import_library}")
    install(FILES "${import_library_path}" DESTINATION "${CMAKE_INSTALL_LIBDIR}")
endif()

add_custom_target(pqc_kit ALL
    COMMAND "${CARGO_EXECUTABLE}" rustc --locked --release --lib -p pqc-kit-ffi
            --target-dir "${cargo_target}" ${rustc_args}
    WORKING_DIRECTORY "${CMAKE_CURRENT_SOURCE_DIR}/.."
    BYPRODUCTS "${library_path}" ${import_library_path}
    VERBATIM
)

install(FILES "${library_path}" DESTINATION "${library_destination}")
install(FILES include/pqc_kit.h DESTINATION "${CMAKE_INSTALL_INCLUDEDIR}")
install(FILES ../LICENSE DESTINATION "${CMAKE_INSTALL_DATADIR}/licenses/PQCKit")
set(package_destination "${CMAKE_INSTALL_LIBDIR}/cmake/PQCKit")
configure_package_config_file(PQCKitConfig.cmake.in "${CMAKE_CURRENT_BINARY_DIR}/PQCKitConfig.cmake"
    INSTALL_DESTINATION "${package_destination}"
    PATH_VARS library_destination CMAKE_INSTALL_INCLUDEDIR CMAKE_INSTALL_LIBDIR
)
write_basic_package_version_file("${CMAKE_CURRENT_BINARY_DIR}/PQCKitConfigVersion.cmake"
    COMPATIBILITY SameMajorVersion
)
install(FILES "${CMAKE_CURRENT_BINARY_DIR}/PQCKitConfig.cmake"
              "${CMAKE_CURRENT_BINARY_DIR}/PQCKitConfigVersion.cmake"
        DESTINATION "${package_destination}")
