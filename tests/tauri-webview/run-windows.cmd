@echo off
setlocal
pushd "%~dp0" || exit /b 1
if not defined AWS_LC_SYS_PREBUILT_NASM set "AWS_LC_SYS_PREBUILT_NASM=1"
call npm.cmd ci --no-audit --no-fund && call npm.cmd run build && node run-host.mjs
set "result=%ERRORLEVEL%"
popd
exit /b %result%
