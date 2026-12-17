cmake_minimum_required(VERSION 3.20)
project(vale_core LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

add_library(secp256k1_vendored STATIC
    third_party/secp256k1/src/secp256k1.c
    third_party/secp256k1/src/precomputed_ecmult.c
    third_party/secp256k1/src/precomputed_ecmult_gen.c)
target_include_directories(secp256k1_vendored PUBLIC third_party/secp256k1/include)
target_compile_definitions(secp256k1_vendored INTERFACE SECP256K1_STATIC PRIVATE ENABLE_MODULE_RECOVERY=1 ECMULT_WINDOW_SIZE=15 COMB_BLOCKS=43 COMB_TEETH=6)

add_library(monocypher_vendored STATIC
    src/curve.c
    third_party/monocypher/monocypher-ed25519.c)
target_include_directories(monocypher_vendored PUBLIC third_party/monocypher)

file(GLOB CORE_SOURCES CONFIGURE_DEPENDS src/*.cpp)
add_library(vale_core STATIC ${CORE_SOURCES})
target_include_directories(vale_core PUBLIC include)
target_link_libraries(vale_core PUBLIC secp256k1_vendored monocypher_vendored)
if(MSVC)
    target_compile_options(vale_core PRIVATE /W4)
else()
    target_compile_options(vale_core PRIVATE -Wall -Wextra -Wpedantic)
endif()

option(VALE_TESTS "Build the core tests" ON)
if(VALE_TESTS)
    enable_testing()
    file(GLOB TEST_SOURCES CONFIGURE_DEPENDS tests/*.cpp)
    add_executable(vale_tests ${TEST_SOURCES})
    target_link_libraries(vale_tests PRIVATE vale_core)
    add_test(NAME vale_tests COMMAND vale_tests)
endif()
