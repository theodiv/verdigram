# tests/support/reference.rs copies this recipe beside the driver as
# CMakeLists.txt.

cmake_minimum_required(VERSION 3.10 FATAL_ERROR)

project(VerdigramReference LANGUAGES CXX)

set(TELEGRAM_BOT_API_DIR "" CACHE PATH "A copy of telegram-bot-api at its pin, with its td")
if (NOT EXISTS "${TELEGRAM_BOT_API_DIR}/telegram-bot-api/Client.cpp")
  message(FATAL_ERROR "TELEGRAM_BOT_API_DIR must name a copy of telegram-bot-api")
endif()

# The server's own CMakeLists.txt configures td as the server's build does.
add_subdirectory("${TELEGRAM_BOT_API_DIR}" telegram-bot-api EXCLUDE_FROM_ALL)

# The server's compiler setup, repeated for the driver's own target.
set(CMAKE_MODULE_PATH "${TELEGRAM_BOT_API_DIR}/td/CMake" "${CMAKE_MODULE_PATH}")
set(CMAKE_THREAD_PREFER_PTHREAD ON)
set(THREADS_PREFER_PTHREAD_FLAG ON)
find_package(Threads REQUIRED)
if (THREADS_HAVE_PTHREAD_ARG)
  set(CMAKE_CXX_FLAGS "${CMAKE_CXX_FLAGS} -pthread")
endif()
include(TdSetUpCompiler)
td_set_up_compiler()

# The server's sources but telegram-bot-api.cpp, which holds main, and
# Client.cpp, which reference.cpp includes whole.
set(SERVER_DIR "${TELEGRAM_BOT_API_DIR}/telegram-bot-api")
add_executable(reference
  reference.cpp
  "${SERVER_DIR}/ClientManager.cpp"
  "${SERVER_DIR}/HttpConnection.cpp"
  "${SERVER_DIR}/HttpStatConnection.cpp"
  "${SERVER_DIR}/Query.cpp"
  "${SERVER_DIR}/Stats.cpp"
  "${SERVER_DIR}/Watchdog.cpp"
  "${SERVER_DIR}/WebhookActor.cpp"
)
target_include_directories(reference PRIVATE "${TELEGRAM_BOT_API_DIR}")
target_link_libraries(reference PRIVATE memprof tdactor tdcore tddb tdnet tdutils)
