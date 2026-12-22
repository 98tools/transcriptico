@echo off
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvarsarm64.bat"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where link
cargo build --target-dir target %*
