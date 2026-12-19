@echo off
rem 格舟 FormatFerry · 自包含网页包启动脚本（Windows）
rem 本机启动内置后端并打开浏览器，默认只监听 127.0.0.1，不连接任何远程服务。
rem 如需局域网其它设备访问，先在命令行设置 FORMATFERRY_BIND=0.0.0.0:8787
setlocal

set "DIR=%~dp0"
set "FORMATFERRY_PWA_DIR=%DIR%pwa"
if "%FORMATFERRY_BIND%"=="" set "FORMATFERRY_BIND=127.0.0.1:8787"
set "FORMATFERRY_DATA=%DIR%data"
if not exist "%FORMATFERRY_DATA%" mkdir "%FORMATFERRY_DATA%"

if not exist "%DIR%bin\formatferry-server.exe" (
  echo 未找到后端程序：%DIR%bin\formatferry-server.exe
  exit /b 1
)

start "" "http://%FORMATFERRY_BIND%/"
echo FormatFerry 运行在 http://%FORMATFERRY_BIND%/ （关闭本窗口即退出）
"%DIR%bin\formatferry-server.exe"
