$ErrorActionPreference = "Stop"

$DistDir = Join-Path $PSScriptRoot "dist"
$Port = 8787

if (-not (Test-Path $DistDir)) {
    throw "Folder dist/ belum ada. Jalankan build_portable.ps1 terlebih dahulu."
}

$LanIps = Get-NetIPAddress -AddressFamily IPv4 |
    Where-Object { $_.IPAddress -notmatch '^(127\.|169\.254\.)' } |
    Select-Object -ExpandProperty IPAddress

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host " AjwanPlay Private Update Server (Read-Only dist/)" -ForegroundColor Cyan
Write-Host " Port: $Port" -ForegroundColor Green
foreach ($ip in $LanIps) {
    Write-Host " URL untuk PC Teman: http://${ip}:${Port}/version.json" -ForegroundColor Yellow
}
Write-Host " Tekan Ctrl+C untuk berhenti." -ForegroundColor Gray
Write-Host "==========================================================" -ForegroundColor Cyan

Push-Location $DistDir
try {
    python -m http.server $Port --bind 0.0.0.0
} finally {
    Pop-Location
}
