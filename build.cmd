@rem Double-click to build. "build.cmd -Install" also fetches Rust and the C++ build tools if they are missing.
@powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0build.ps1" %*
@if "%~1"=="" pause
