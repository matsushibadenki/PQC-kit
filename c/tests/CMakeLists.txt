cmake_minimum_required(VERSION 3.21)
project(PQCKitConsumers LANGUAGES C CXX)

enable_testing()
find_package(PQCKit CONFIG REQUIRED)

add_executable(pqc_c profile.c)
set_target_properties(pqc_c PROPERTIES C_STANDARD 11 C_STANDARD_REQUIRED ON C_EXTENSIONS OFF)
add_executable(pqc_cpp device.cpp)
set_target_properties(pqc_cpp PROPERTIES CXX_STANDARD 17 CXX_STANDARD_REQUIRED ON CXX_EXTENSIONS OFF)
foreach(consumer IN ITEMS pqc_c pqc_cpp)
    target_link_libraries(${consumer} PRIVATE PQCKit::PQCKit)
    if(MSVC)
        target_compile_definitions(${consumer} PRIVATE _CRT_SECURE_NO_WARNINGS)
        target_compile_options(${consumer} PRIVATE /W4)
    else()
        target_compile_options(${consumer} PRIVATE -Wall -Wextra -Wpedantic -Werror)
    endif()
    if(WIN32)
        target_link_libraries(${consumer} PRIVATE PQCKit::WindowsLogin)
        set_target_properties(${consumer} PROPERTIES RUNTIME_OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/${consumer}")
        add_custom_command(TARGET ${consumer} POST_BUILD
            COMMAND "${CMAKE_COMMAND}" -E copy_if_different
                    "$<TARGET_FILE:PQCKit::PQCKit>" "$<TARGET_FILE_DIR:${consumer}>"
            VERBATIM
        )
    endif()
endforeach()

set(fixtures "${CMAKE_CURRENT_SOURCE_DIR}/../../swift/Tests/PQCKitTests/Profile1")
add_test(NAME c_profile COMMAND pqc_c WORKING_DIRECTORY "${fixtures}")
add_test(NAME cpp_profile COMMAND pqc_cpp)

set(PQC_LOGIN_SERVER "" CACHE FILEPATH "Optional pqc-login executable for the HTTP login tests")
if(PQC_LOGIN_SERVER)
    find_package(Python3 REQUIRED COMPONENTS Interpreter)
    foreach(language IN ITEMS c cpp)
        add_test(NAME ${language}_http_login COMMAND Python3::Interpreter "${CMAKE_CURRENT_SOURCE_DIR}/login.py"
            "${PQC_LOGIN_SERVER}" "$<TARGET_FILE:pqc_${language}>" "${fixtures}")
        set_tests_properties(${language}_http_login PROPERTIES TIMEOUT 45)
    endforeach()
endif()
