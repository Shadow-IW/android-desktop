param([string]$AssetDirectory)
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot)
try {
  cargo build --release
  if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed' }
  $payloadPath = Join-Path (Get-Location) 'target/offline-payload.bin'
  python installer/pack.py $payloadPath target/release/windowbridge.exe target/release/android-emulator.exe target/release/windowbridge-runtime.exe
  if ($LASTEXITCODE -ne 0) { throw 'Packing failed' }
  $env:WB_PAYLOAD = $payloadPath
  rustc --edition 2021 installer/setup.rs -C opt-level=s -C strip=symbols -o target/setup-base.exe
  if ($LASTEXITCODE -ne 0) { throw 'Installer build failed' }
  if ($AssetDirectory) {
    python installer/assets.py zip $AssetDirectory target/offline-assets.zip
    if ($LASTEXITCODE -ne 0) { throw 'Asset packing failed' }
    python installer/assets.py append target/setup-base.exe target/offline-assets.zip Android-Desktop-Setup.exe
    if ($LASTEXITCODE -ne 0) { throw 'Installer assembly failed' }
  } else {
    Copy-Item target/setup-base.exe Android-Desktop-Setup.exe
  }
} finally { Pop-Location }
