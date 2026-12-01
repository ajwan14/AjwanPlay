$ErrorActionPreference = "Stop"

$SdkRoot = "$env:LOCALAPPDATA\Android\Sdk"
$PlatformJar = "$SdkRoot\platforms\android-35\android.jar"
$D8 = "$SdkRoot\build-tools\36.0.0\d8.bat"

if (-not (Test-Path $PlatformJar)) {
    throw "android.jar not found at $PlatformJar"
}
if (-not (Test-Path $D8)) {
    throw "d8.bat not found at $D8"
}

$OutDir = "$PSScriptRoot\build"
$ClassesDir = "$OutDir\classes"
New-Item -ItemType Directory -Force -Path $ClassesDir | Out-Null

$JavaFiles = Get-ChildItem -Path "$PSScriptRoot\src" -Filter "*.java" -Recurse | ForEach-Object { $_.FullName }

Write-Host "[1/2] Compiling Java sources..."
javac --release 11 -cp $PlatformJar -d $ClassesDir $JavaFiles
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "[2/2] Packaging DEX into agent.jar..."
$ClassFiles = Get-ChildItem -Path $ClassesDir -Filter "*.class" -Recurse | ForEach-Object { $_.FullName }
& $D8 --output "$OutDir\agent.jar" --lib $PlatformJar $ClassFiles
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "Built: $OutDir\agent.jar"
