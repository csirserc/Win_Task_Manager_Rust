#Requires -Version 5.1
<#
.SYNOPSIS
    Builds Rust Task Manager in release mode and stages the portable release
    assets in dist\.

.DESCRIPTION
    The exe is completely self-contained: Noto Sans / Noto Sans Mono fonts,
    the application icon and the DPI-aware manifest are embedded in the
    binary. Copy just that one file anywhere (USB stick, network share, ...)
    and run it; the only things it writes are
    %APPDATA%\RustTaskManager\settings.json when you change a setting and the
    optional HKCU Run entry you can toggle from Settings > Startup.

    Outputs in dist\:
      RustTaskManager.exe                                  plain portable exe
      RustTaskManager-<ver>-windows-x64.exe                versioned copy of the exe
      RustTaskManager-<ver>-windows-x64-portable.zip       exe + licence / EULA / README / notices
      SHA256SUMS.txt                                       checksums for the assets above

.PARAMETER OutputDir
    Destination folder (default: dist).

.PARAMETER SkipBuild
    Package the existing target\release\rust-task-manager.exe without rebuilding.
#>
param(
    [string]$OutputDir = "dist",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $root

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
    if (Test-Path $cargoBin) { $env:Path = "$cargoBin;$env:Path" }
}

if (-not $SkipBuild) {
    # rustc normally discovers the MSVC toolchain on its own, but some
    # machines (fresh VS Build Tools installs) need LIB pointed at the
    # onecore + Windows Kits libraries. Fill it in only when it is missing.
    if (-not $env:LIB) {
        $msvc = Get-ChildItem "C:\Program Files\Microsoft Visual Studio" -Directory -ErrorAction SilentlyContinue |
            Sort-Object Name -Descending |
            ForEach-Object { Get-ChildItem (Join-Path $_.FullName "Community\VC\Tools\MSVC") -Directory -ErrorAction SilentlyContinue } |
            Sort-Object Name -Descending |
            Select-Object -First 1
        $kits = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\Lib" -Directory -ErrorAction SilentlyContinue |
            Sort-Object Name -Descending |
            Select-Object -First 1
        if ($msvc -and $kits) {
            $env:LIB = @(
                (Join-Path $msvc.FullName "lib\onecore\x64"),
                (Join-Path $kits.FullName "um\x64"),
                (Join-Path $kits.FullName "ucrt\x64")
            ) -join ';'
        }
    }

    Write-Host "Building Rust Task Manager (release)..."
    cargo build --release -p tm-app
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
}

$exe = Join-Path $root "target\release\rust-task-manager.exe"
if (-not (Test-Path $exe)) { throw "Release binary not found at $exe. Run without -SkipBuild first." }

$version = ([regex]::Match((Get-Content (Join-Path $root "Cargo.toml") -Raw), '(?m)^version = "([^"]+)"')).Groups[1].Value
if (-not $version) { throw "Could not read the workspace version from Cargo.toml" }
$baseName = "RustTaskManager-$version-windows-x64"

$outDir = Join-Path $root $OutputDir
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

# 1. Plain portable exe (what most people copy around).
$dest = Join-Path $outDir "RustTaskManager.exe"
Copy-Item $exe $dest -Force

# 2. Versioned exe (what the GitHub release attaches directly).
$versionedExe = Join-Path $outDir "$baseName.exe"
Copy-Item $exe $versionedExe -Force

# 3. Portable zip: the exe plus licence / EULA / README / third-party notices.
$stageRoot = Join-Path $outDir "_stage"
$stage = Join-Path $stageRoot $baseName
Remove-Item $stageRoot -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $stage | Out-Null
Copy-Item $exe (Join-Path $stage "RustTaskManager.exe")
foreach ($doc in @("README.md", "EULA.md", "LICENSE.md", "THIRD_PARTY_NOTICES.md")) {
    $src = Join-Path $root $doc
    if (Test-Path $src) { Copy-Item $src (Join-Path $stage $doc) }
}
$zip = Join-Path $outDir "$baseName-portable.zip"
Remove-Item $zip -Force -ErrorAction SilentlyContinue
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip -CompressionLevel Optimal
Remove-Item $stageRoot -Recurse -Force -ErrorAction SilentlyContinue

# 4. Checksums for the release assets.
$sums = Join-Path $outDir "SHA256SUMS.txt"
$assets = @($zip, $versionedExe)
($assets | ForEach-Object {
    $hash = (Get-FileHash -Path $_ -Algorithm SHA256).Hash.ToLower()
    "$hash  $(Split-Path $_ -Leaf)"
}) | Set-Content -Path $sums -Encoding ASCII

Write-Host ""
Write-Host "Portable release assets ready ($version):"
Get-ChildItem $outDir -File | Sort-Object Name | ForEach-Object {
    "  {0,-58} {1,7:N1} MB" -f $_.Name, ($_.Length / 1MB)
}
Write-Host ""
Get-Content $sums | ForEach-Object { Write-Host "  $_" }
Write-Host ""
Write-Host "Tip: enable 'Start with Windows' in Settings > Startup to launch it automatically at sign-in."
