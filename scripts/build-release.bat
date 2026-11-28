@echo off
REM Build a release bundle of ting and ting-art for Windows.
REM Output: target\release\*.exe plus a zip-ready folder in dist\windows.
setlocal
cd /d "%~dp0.."

echo Building ting release (Windows MSVC)...
cargo build --release || exit /b 1

if not exist dist\windows mkdir dist\windows
copy /Y target\release\ting.exe dist\windows\ting.exe
copy /Y target\release\ting-art.exe dist\windows\ting-art.exe

echo Done. Binaries are in dist\windows.
echo Put both on PATH; global media keys register automatically.
