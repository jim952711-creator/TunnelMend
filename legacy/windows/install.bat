@echo off
chcp 65001 >nul
cd /d "%~dp0"

REM 自动请求管理员 + 绕过 PowerShell 脚本执行策略
>nul 2>&1 "%SYSTEMROOT%\system32\cacls.exe" "%SYSTEMROOT%\system32\config\system"
if %errorlevel% NEQ 0 (
    echo 正在请求管理员权限...
    powershell -NoProfile -ExecutionPolicy Bypass -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)

echo.
echo ========================================
echo   TunnelMend Windows 一键安装
echo ========================================
echo.

powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1"
set ERR=%errorlevel%

echo.
if %ERR% NEQ 0 (
    echo 安装失败，错误码: %ERR%
) else (
    echo 安装完成。
)
echo.
pause
exit /b %ERR%
