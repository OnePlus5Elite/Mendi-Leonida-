@echo off
setlocal
cd /d "%~dp0"
set "XENBAT=%~dp0XEN\RAZDA4A XEN.bat"
if not exist "%XENBAT%" set "XENBAT=%~dp0XEN\RAZDA4A-XEN-main\RAZDA4A XEN.bat"
if not exist "%XENBAT%" (
    echo Unpack Mendi-Leonida-v0.3.2-XEN-AMD.zip into the XEN folder first.
    echo The file XEN\RAZDA4A XEN.bat or XEN\RAZDA4A-XEN-main\RAZDA4A XEN.bat must exist.
    echo.
    pause
    exit /b 1
)
call "%XENBAT%" %*
