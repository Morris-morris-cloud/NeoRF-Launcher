cmake_minimum_required(VERSION 3.20)
project(NeoRFBootstrap LANGUAGES CXX RC)

file(READ "${CMAKE_CURRENT_SOURCE_DIR}/../app/pubspec.yaml" NEORF_PUBSPEC)
string(REGEX MATCH "version:[ \t]*([0-9]+\\.[0-9]+\\.[0-9]+[-0-9A-Za-z.]*)" NEORF_VERSION_MATCH "${NEORF_PUBSPEC}")
if(NOT NEORF_VERSION_MATCH)
  message(FATAL_ERROR "Unable to read version from app/pubspec.yaml")
endif()
set(NEORF_VERSION_STRING "${CMAKE_MATCH_1}")
string(REGEX MATCH "^([0-9]+)\\.([0-9]+)\\.([0-9]+)" NEORF_NUMERIC_MATCH "${NEORF_VERSION_STRING}")
if(NOT NEORF_NUMERIC_MATCH)
  message(FATAL_ERROR "Unable to parse version from app/pubspec.yaml")
endif()
set(NEORF_VERSION_MAJOR "${CMAKE_MATCH_1}")
set(NEORF_VERSION_MINOR "${CMAKE_MATCH_2}")
set(NEORF_VERSION_PATCH "${CMAKE_MATCH_3}")
set(NEORF_VERSION_BUILD "0")
configure_file("${CMAKE_CURRENT_SOURCE_DIR}/NeoRFVersion.h.in" "${CMAKE_CURRENT_BINARY_DIR}/NeoRFVersion.h" @ONLY)

add_executable(NeoRF WIN32
  "NeoRFBootstrap.cpp"
  "NeoRFBootstrap.rc"
  "NeoRFBootstrap.manifest"
)

target_compile_features(NeoRF PRIVATE cxx_std_17)
target_compile_options(NeoRF PRIVATE /W4 /WX /utf-8 /permissive- /wd4100)
target_compile_definitions(NeoRF PRIVATE UNICODE _UNICODE NOMINMAX WIN32_LEAN_AND_MEAN)
set_property(TARGET NeoRF PROPERTY MSVC_RUNTIME_LIBRARY "MultiThreaded")
target_include_directories(NeoRF PRIVATE "${CMAKE_CURRENT_BINARY_DIR}")
target_link_libraries(NeoRF PRIVATE cabinet user32 advapi32)
set_target_properties(NeoRF PROPERTIES OUTPUT_NAME "NeoRF")
