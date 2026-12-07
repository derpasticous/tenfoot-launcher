# Speech recognition (launcherd feature `voice`): makes the whisper.cpp build
# optimised on MSVC. The cmake crate sets CMAKE_<LANG>_FLAGS_RELEASE for the
# Visual Studio generator from cc's flags with every /O flag taken out, which
# left whisper.cpp unoptimised (about ten times slower). Named by
# CMAKE_TOOLCHAIN_FILE in .cargo/config.toml; only acts with the Visual Studio
# generator (read before the compiler is known, so MSVC is not set yet).
if(CMAKE_GENERATOR MATCHES "Visual Studio")
  foreach(lang C CXX)
    if(NOT CMAKE_${lang}_FLAGS_RELEASE MATCHES "/O2")
      set(CMAKE_${lang}_FLAGS_RELEASE "${CMAKE_${lang}_FLAGS_RELEASE} /O2 /Ob2 /DNDEBUG" CACHE STRING "" FORCE)
    endif()
  endforeach()
endif()
