param([Parameter(Mandatory=$true)][string]$SdkPath,
      [Parameter(Mandatory=$true)][string]$AvdName,
      [Parameter(Mandatory=$true)][string]$ScrcpyPath)
$ErrorActionPreference = 'Stop'
if (!(Test-Path (Join-Path $SdkPath 'emulator\emulator.exe'))) { throw 'Android emulator not found in SDK.' }
if (!(Test-Path (Join-Path $SdkPath 'platform-tools\adb.exe'))) { throw 'Android platform-tools not found.' }
if (!(Test-Path $ScrcpyPath)) { throw 'scrcpy executable not found.' }
[Environment]::SetEnvironmentVariable('ANDROID_HOME', $SdkPath, 'User')
[Environment]::SetEnvironmentVariable('WINDOWBRIDGE_AVD', $AvdName, 'User')
[Environment]::SetEnvironmentVariable('WINDOWBRIDGE_SCRCPY', $ScrcpyPath, 'User')
Write-Host 'Settings saved. Restart Windows to ensure new processes inherit them.'
