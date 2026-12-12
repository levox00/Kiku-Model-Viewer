@echo off
setlocal
pushd "%~dp0.." || exit /b 1
if "%~1"=="" (
    python lab\viewer\viewer.py launch
) else (
    python lab\viewer\viewer.py launch "%~f1"
)
if errorlevel 1 pause
popd
