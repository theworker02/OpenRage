cmake_minimum_required(VERSION 3.16)
project(openrage_bullet_bridge LANGUAGES CXX)

if(NOT DEFINED BULLET3_DIR)
  message(FATAL_ERROR "BULLET3_DIR is required")
endif()

set(BUILD_BULLET2_DEMOS OFF CACHE BOOL "" FORCE)
set(BUILD_CPU_DEMOS OFF CACHE BOOL "" FORCE)
set(BUILD_OPENGL3_DEMOS OFF CACHE BOOL "" FORCE)
set(BUILD_EXTRAS OFF CACHE BOOL "" FORCE)
set(INSTALL_LIBS OFF CACHE BOOL "" FORCE)
add_subdirectory(${BULLET3_DIR} bullet3 EXCLUDE_FROM_ALL)

add_library(openrage_bullet_bridge STATIC bullet_bridge.cpp)
target_compile_features(openrage_bullet_bridge PRIVATE cxx_std_17)
target_include_directories(openrage_bullet_bridge PRIVATE ${BULLET3_DIR}/src)
target_link_libraries(openrage_bullet_bridge PRIVATE BulletDynamics BulletCollision LinearMath)
