@echo off
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvarsarm64_amd64.bat"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where link
where rustc
cargo +stable-x86_64-pc-windows-msvc build %*
