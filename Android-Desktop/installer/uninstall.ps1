$ErrorActionPreference = 'SilentlyContinue'
$root = Join-Path $env:LOCALAPPDATA 'AndroidDesktop\bin'
Get-Process 'Android Manager','Android Emulator','windowbridge-runtime' | Stop-Process -Force
Remove-Item -Recurse -Force (Join-Path ([Environment]::GetFolderPath('StartMenu')) 'Programs\Android Desktop')
Remove-Item -Recurse -Force 'HKCU:\Software\Classes\SystemFileAssociations\.apk\shell\AndroidDesktop'
Remove-Item -Recurse -Force 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\AndroidDesktop'
Remove-Item -Recurse -Force $root
# Android user data stays in AndroidDesktop\data.
