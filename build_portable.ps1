$ErrorActionPreference = "Stop"

$Root = $PSScriptRoot
$PortableDir = Join-Path $Root "portable"
$DistDir = Join-Path $Root "dist"

Write-Host "[1/5] Building Android Agent..."
& powershell -ExecutionPolicy Bypass -File (Join-Path $Root "android-agent\build.ps1")
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "[2/5] Running Rust tests & Release build..."
$env:Path = [System.Environment]::GetEnvironmentVariable("Path", "Machine") + ";" + [System.Environment]::GetEnvironmentVariable("Path", "User")
Push-Location (Join-Path $Root "pc-client")
try {
    cargo test
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    cargo build --release
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    Pop-Location
}

Write-Host "[3/5] Packaging Portable distribution into $PortableDir..."
New-Item -ItemType Directory -Force -Path $PortableDir | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $PortableDir "android-agent\build") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $PortableDir "profiles") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $PortableDir "screenshots") | Out-Null

# Remove legacy binary name if present
Remove-Item -Force (Join-Path $PortableDir "pcremoteandro.exe") -ErrorAction SilentlyContinue

Copy-Item -Force (Join-Path $Root "pc-client\target\release\ajwanplay.exe") (Join-Path $PortableDir "AjwanPlay.exe")
Copy-Item -Force (Join-Path $Root "android-agent\build\agent.jar") (Join-Path $PortableDir "android-agent\build\agent.jar")
Copy-Item -Force (Join-Path $Root "profiles\*.json") (Join-Path $PortableDir "profiles\")

# Bundle ADB platform-tools if installed locally for zero-dependency portability
$SdkTools = "$env:LOCALAPPDATA\Android\Sdk\platform-tools"
if (Test-Path "$SdkTools\adb.exe") {
    $TargetTools = Join-Path $PortableDir "platform-tools"
    New-Item -ItemType Directory -Force -Path $TargetTools | Out-Null
    foreach ($f in @("adb.exe", "AdbWinApi.dll", "AdbWinUsbApi.dll")) {
        $src = Join-Path $SdkTools $f
        if (Test-Path $src) { Copy-Item -Force $src (Join-Path $TargetTools $f) }
    }
}

$LicenseText = @"
MIT License

Copyright (c) 2026 ajwan1401

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
"@
Set-Content -Encoding UTF8 -Path (Join-Path $PortableDir "LICENSE.txt") -Value $LicenseText

$ReadmeText = @"
AjwanPlay v0.1.0 (Portable Edition)
Created by ajwan1401 | Copyright (c) 2026 ajwan1401

Cara Pakai:
1. Aktifkan USB Debugging di HP Android.
2. Colokkan HP ke PC via USB (atau klik tombol Wi-Fi di toolbar untuk Wireless ADB).
3. Jalankan AjwanPlay.exe.

Shortcut:
- CTRL : Masuk/keluar Mode Tembak (Mouse = Aim senjata)
- F12  : Visual Keybind Editor (Drag & Drop, Smart Capture)
- F2   : Tampilkan/sembunyikan Key-Hint HUD
- F3   : Matikan/nyalakan layar fisik HP
- F5   : Mute/unmute audio
- F11  : Fullscreen
- =    : Auto-Sprint
"@
Set-Content -Encoding UTF8 -Path (Join-Path $PortableDir "README.txt") -Value $ReadmeText

Write-Host "[4/5] Creating distributable ZIP archive & version.json..."
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
$ZipName = "AjwanPlay-v0.1.0-win64-portable.zip"
$ZipPath = Join-Path $DistDir $ZipName
Compress-Archive -Path "$PortableDir\*" -DestinationPath $ZipPath -Force

$Sha256 = (Get-FileHash -Algorithm SHA256 $ZipPath).Hash
$LanIp = (Get-NetIPAddress -AddressFamily IPv4 | Where-Object { $_.IPAddress -notmatch '^(127\.|169\.254\.)' } | Select-Object -First 1 -ExpandProperty IPAddress)
if (-not $LanIp) { $LanIp = "127.0.0.1" }

$VersionManifest = @{
    version  = "0.1.0"
    build_id = if ($env:AJWAN_BUILD_ID) { $env:AJWAN_BUILD_ID } else { "" }
    zip_url  = "http://${LanIp}:8787/$ZipName"
    sha256   = $Sha256
    notes    = "AjwanPlay Portable by ajwan1401"
} | ConvertTo-Json -Depth 3
Set-Content -Encoding UTF8 -Path (Join-Path $DistDir "version.json") -Value $VersionManifest

$UpdateCfgPath = Join-Path $PortableDir "update_config.json"
if (-not (Test-Path $UpdateCfgPath)) {
    $DefaultCfg = @{ update_url = "https://api.github.com/repos/ajwan14/AjwanPlay/releases/latest" } | ConvertTo-Json
    Set-Content -Encoding UTF8 -Path $UpdateCfgPath -Value $DefaultCfg
}

Write-Host "[5/5] Done! Portable: $PortableDir | Zip: $ZipPath | Manifest: $DistDir\version.json"
