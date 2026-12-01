param(
    [string]$Token = $env:GITHUB_TOKEN,
    [string]$Owner = "ajwan14",
    [string]$Repo = "AjwanPlay",
    [string]$Tag = "v0.1.0"
)

$ErrorActionPreference = "Stop"
if (-not $Token) {
    throw "Set `$env:GITHUB_TOKEN terlebih dahulu atau kirim parameter -Token"
}

& powershell -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "build_portable.ps1")
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$ZipName = "AjwanPlay-$Tag-win64-portable.zip"
$ZipPath = Join-Path $PSScriptRoot "dist\$ZipName"
if (-not (Test-Path $ZipPath)) {
    throw "ZIP tidak ditemukan di $ZipPath"
}

$hdr = @{
    Authorization = "Bearer $Token"
    Accept        = "application/vnd.github+json"
    "User-Agent"  = "AjwanPlay-Publisher"
}

$rel = $null
try {
    $rel = Invoke-RestMethod -Uri "https://api.github.com/repos/$Owner/$Repo/releases/tags/$Tag" -Headers $hdr
    Write-Host "Mengganti asset pada release yang sudah ada ($Tag)..."
    foreach ($a in $rel.assets) {
        Invoke-RestMethod -Method Delete -Uri "https://api.github.com/repos/$Owner/$Repo/releases/assets/$($a.id)" -Headers $hdr | Out-Null
    }
} catch {
    Write-Host "Membuat release awal $Tag..."
    $relBody = @{
        tag_name   = $Tag
        name       = "AjwanPlay $Tag (Portable)"
        body       = "AjwanPlay Portable by ajwan1401 (Auto-Replace Release)"
        draft      = $false
        prerelease = $false
    } | ConvertTo-Json
    $rel = Invoke-RestMethod -Method Post -Uri "https://api.github.com/repos/$Owner/$Repo/releases" -Headers $hdr -Body $relBody -ContentType "application/json"
}

$uploadUrl = ($rel.upload_url -replace '\{\?name,label\}$', '') + "?name=$ZipName"
$zipBytes = [System.IO.File]::ReadAllBytes($ZipPath)
$asset = Invoke-RestMethod -Method Post -Uri $uploadUrl -Headers $hdr -Body $zipBytes -ContentType "application/zip"
Write-Host "Release updated in-place: $($rel.html_url)"
Write-Host "Asset URL: $($asset.browser_download_url)"
