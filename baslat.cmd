@echo off
chcp 65001 >nul
title Video Ekibi Stüdyo
cd /d "%~dp0"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>nul || (echo Rust kurulu değil. https://rustup.rs adresinden kurup bu dosyayı yeniden açın. & pause & exit /b 1)
echo Stüdyo hazırlanıyor. İlk açılış birkaç dakika sürer.
cargo build --release --quiet
if not exist target\release\video-ekibi.exe (echo Derlenemedi. Yukarıdaki iletiyi kontrol edin. & pause & exit /b 1)
target\release\video-ekibi.exe %*
if errorlevel 1 pause
