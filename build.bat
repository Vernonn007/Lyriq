@echo off
cd /d "%~dp0"
where cargo >nul 2>nul || (echo Rust is not installed. Get it from https://rustup.rs and run this again. & pause & exit /b 1)
cargo build --release || (echo. & echo The build failed. The lines above say why. & pause & exit /b 1)
copy /y "target\release\lyriq.exe" "Lyriq.exe" >nul
copy /b /y "target\release\lyriq.exe"+"assets\setup.mark" "LyriqSetup.exe" >nul
echo.
echo Done: Lyriq.exe runs as it is, LyriqSetup.exe installs it
pause
