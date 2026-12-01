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

$BuildId = "b" + [DateTimeOffset]::UtcNow.ToString("yyyyMMdd-HHmmss")
$env:AJWAN_BUILD_ID = $BuildId
Write-Host "Building AjwanPlay $Tag (Build ID: $BuildId)..."

& powershell -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "build_portable.ps1")
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$ZipName = "AjwanPlay-$Tag-win64-portable.zip"
$ZipPath = Join-Path $PSScriptRoot "dist\$ZipName"
if (-not (Test-Path $ZipPath)) {
    throw "ZIP tidak ditemukan di $ZipPath"
}
$Sha256 = (Get-FileHash -Algorithm SHA256 $ZipPath).Hash

$hdr = @{
    Authorization = "Bearer $Token"
    Accept        = "application/vnd.github+json"
    "User-Agent"  = "AjwanPlay-Publisher"
}

$rel = $null
try {
    $rel = Invoke-RestMethod -Uri "https://api.github.com/repos/$Owner/$Repo/releases/tags/$Tag" -Headers $hdr
    Write-Host "Mengganti asset & Build ID pada release yang sudah ada ($Tag -> $BuildId)..."
    $patchBody = @{
        name = "AjwanPlay $Tag (Build $BuildId)"
        body = "AjwanPlay $Tag Portable by ajwan1401`nBuild ID: $BuildId`nSHA256: $Sha256`n- Clean UI/UX tanpa missing-glyph icon`n- Koneksi HP stabil (60fps + clean socket)`n- Smart Loot F/G/H, Smart Fire Mode B, Scope Adjust Scroll"
    } | ConvertTo-Json
    $rel = Invoke-RestMethod -Method Patch -Uri "https://api.github.com/repos/$Owner/$Repo/releases/$($rel.id)" -Headers $hdr -Body $patchBody -ContentType "application/json"
    foreach ($a in $rel.assets) {
        Invoke-RestMethod -Method Delete -Uri "https://api.github.com/repos/$Owner/$Repo/releases/assets/$($a.id)" -Headers $hdr | Out-Null
    }
} catch {
    Write-Host "Membuat release awal $Tag..."
    $relBody = @{
        tag_name   = $Tag
        name       = "AjwanPlay $Tag (Build $BuildId)"
        body       = "AjwanPlay $Tag Portable by ajwan1401`nBuild ID: $BuildId`nSHA256: $Sha256"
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
