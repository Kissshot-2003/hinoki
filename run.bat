@echo off
chcp 65001 >nul
cd /d "%~dp0"

set "BUILD_DIR=target\release"
if defined CARGO_TARGET_DIR set "BUILD_DIR=%CARGO_TARGET_DIR%\release"

echo [1/3] Building Rust core (wgpu + PyO3 + AccessKit)...
set "CARGO_BUILD_JOBS=2"
cargo build --release --features python --offline
if errorlevel 1 (
  echo Offline cache miss, retrying online...
  cargo build --release --features python
)
if errorlevel 1 exit /b 1

echo [2/3] Installing Python extension...
copy /Y "%BUILD_DIR%\hinoki.dll" hinoki.pyd >nul
if errorlevel 1 exit /b 1

if /i "%~1"=="selftest" (
  echo [3/3] Running Python tests ^(pytest^)...
  python -m pytest tests_py -q
  exit /b %errorlevel%
)

echo [3/3] Running demo...
python -u demo.py
