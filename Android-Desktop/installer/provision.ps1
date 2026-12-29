param([Parameter(Mandatory=$true)][string]$SdkPath,
      [string]$AvdName='WindowBridge',
      [string]$Image='system-images;android-34;google_apis_playstore;x86_64',
      [string]$ScrcpyPath)
$ErrorActionPreference = 'Stop'
$sdkmanager = Join-Path $SdkPath 'cmdline-tools\latest\bin\sdkmanager.bat'
$avdmanager = Join-Path $SdkPath 'cmdline-tools\latest\bin\avdmanager.bat'
if (!(Test-Path $sdkmanager) -or !(Test-Path $avdmanager)) {
  throw 'Install Android command-line tools under cmdline-tools\latest first. See https://developer.android.com/studio'
}
Write-Host 'Review the Android SDK licenses before continuing.'
& $sdkmanager "--sdk_root=$SdkPath" --licenses
if ($LASTEXITCODE -ne 0) { throw 'License review did not complete.' }
& $sdkmanager "--sdk_root=$SdkPath" 'platform-tools' 'emulator' 'build-tools;34.0.0' $Image
if ($LASTEXITCODE -ne 0) { throw 'SDK package installation failed.' }
'no' | & $avdmanager create avd -n $AvdName -k $Image
if ($LASTEXITCODE -ne 0) { throw 'AVD creation failed. Choose a unique AVD name.' }
if (!$ScrcpyPath -or !(Test-Path $ScrcpyPath)) {
  Write-Host 'Install scrcpy from https://github.com/Genymobile/scrcpy/releases and run configure.ps1 with its path.'
  $ScrcpyPath = ''
}
[Environment]::SetEnvironmentVariable('ANDROID_HOME', $SdkPath, 'User')
[Environment]::SetEnvironmentVariable('WINDOWBRIDGE_AVD', $AvdName, 'User')
if ($ScrcpyPath) { [Environment]::SetEnvironmentVariable('WINDOWBRIDGE_SCRCPY', $ScrcpyPath, 'User') }
Write-Host 'SDK setup complete. Start WindowBridge from a new Windows session.'
