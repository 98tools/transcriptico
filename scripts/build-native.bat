@echo off
setlocal
set "MSVC=C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC\14.44.35207"
set "SDK=C:\Program Files (x86)\Windows Kits\10"
set "SDKVER=10.0.26100.0"
if exist "%MSVC%\bin\Hostarm64\arm64\link.exe" (
  call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvarsarm64.bat"
) else (
  echo Using rust-lld with ARM64 MSVC/SDK libraries
  set "PATH=%MSVC%\bin\Hostarm64\arm64;%MSVC%\bin\Hostx64\arm64;%PATH%"
  set "LIB=%MSVC%\lib\arm64;%SDK%\Lib\%SDKVER%\ucrt\arm64;%SDK%\Lib\%SDKVER%\um\arm64"
  set "INCLUDE=%MSVC%\include;%SDK%\Include\%SDKVER%\ucrt;%SDK%\Include\%SDKVER%\um;%SDK%\Include\%SDKVER%\shared"
  set "RUSTFLAGS=-C linker=rust-lld"
)
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
echo LIB=%LIB%
where link
cargo build %*
