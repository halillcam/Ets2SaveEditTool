param(
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
$AppDir = Join-Path $RepoRoot "app"
$ReleaseDir = Join-Path $AppDir "build\windows\x64\runner\Release"
$DistRoot = Join-Path $RepoRoot "dist"
$StageDir = Join-Path $DistRoot "Ets2SaveEditTool-win-x64"
$ZipPath = Join-Path $DistRoot "Ets2SaveEditTool-win-x64.zip"

$CargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if ((Test-Path $CargoBin) -and -not ($env:PATH -like "*$CargoBin*")) {
    $env:PATH = "$CargoBin;$env:PATH"
}

if (-not $SkipBuild) {
    Write-Host "Building Flutter Windows release bundle..."
    Push-Location $AppDir
    try {
        flutter build windows --release
        if ($LASTEXITCODE -ne 0) {
            throw "flutter build windows --release failed with exit code $LASTEXITCODE"
        }
    }
    finally {
        Pop-Location
    }
}

if (-not (Test-Path $ReleaseDir)) {
    throw "Release output directory not found: $ReleaseDir"
}

if (Test-Path $StageDir) {
    Remove-Item -Recurse -Force $StageDir
}
if (Test-Path $ZipPath) {
    Remove-Item -Force $ZipPath
}

New-Item -ItemType Directory -Force -Path $StageDir | Out-Null
Copy-Item -Recurse -Force (Join-Path $ReleaseDir "*") $StageDir

foreach ($RequiredFile in @("ets2_save_editor.exe", "bridge_api.dll")) {
    $Candidate = Join-Path $StageDir $RequiredFile
    if (-not (Test-Path $Candidate)) {
        throw "Missing required release artifact: $RequiredFile"
    }
}

foreach ($ForbiddenExt in @("*.scs", "*.pmd", "*.pmg", "*.dds", "*.sii")) {
    $Hits = Get-ChildItem -Recurse -File $StageDir -Filter $ForbiddenExt -ErrorAction SilentlyContinue
    if ($Hits) {
        $Names = ($Hits | Select-Object -ExpandProperty FullName) -join ", "
        throw "Forbidden game/save asset found in release bundle: $Names"
    }
}

$LicensePath = Join-Path $RepoRoot "LICENSE"
if (Test-Path $LicensePath) {
    Copy-Item -Force $LicensePath (Join-Path $StageDir "LICENSE")
}
$ReadmePath = Join-Path $RepoRoot "README.md"
if (Test-Path $ReadmePath) {
    Copy-Item -Force $ReadmePath (Join-Path $StageDir "README.md")
}

Write-Host "Compressing portable release archive..."
Compress-Archive -Path (Join-Path $StageDir "*") -DestinationPath $ZipPath -CompressionLevel Optimal

$ZipInfo = Get-Item $ZipPath
Write-Host ("Release package ready: {0} ({1:N2} MB)" -f $ZipInfo.FullName, ($ZipInfo.Length / 1MB))
