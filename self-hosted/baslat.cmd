@echo off
chcp 65001 >nul
title Video Ekibi Stüdyo (Docker)
cd /d "%~dp0"
docker info >nul 2>nul || (echo Docker çalışmıyor. Docker Desktop'ı açıp hazır olunca yeniden deneyin. & pause & exit /b 1)
echo Stüdyo hazırlanıyor. İlk açılışta indirme birkaç dakika sürer.
docker compose up -d --wait
if errorlevel 1 (echo Açılamadı. Yukarıdaki iletiyi kontrol edin. & pause & exit /b 1)
for /f "tokens=2 delims=:" %%p in ('docker compose port studyo 3000') do start "" http://localhost:%%p
