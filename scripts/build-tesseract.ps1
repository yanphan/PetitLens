# Builds minimal static Leptonica and Tesseract for sys-ocr.
# Usage: pwsh scripts/build-tesseract.ps1   (or: powershell -ExecutionPolicy Bypass -File ...)
#
# Output: src-tauri/vendor/tesseract/{include,lib} (git-ignored). sys-ocr links these
# statically, so the app ships only the .traineddata model. Leptonica is built without
# image codecs (OCR gets raw pixels) and Tesseract without training tools, libarchive,
# libcurl, TIFF or OpenMP. Needs git and the Visual Studio C++ build tools with CMake.
# Override the output with $env:TESSERACT_DIR. Re-running with the same versions is a no-op.

param(
  [string] $LeptonicaVersion = "1.85.0",
  [string] $TesseractVersion = "5.5.1"
)

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$prefix = if ($env:TESSERACT_DIR) { $env:TESSERACT_DIR } else { Join-Path $root "src-tauri\vendor\tesseract" }
$stamp = Join-Path $prefix "VERSION"
$wanted = "leptonica $LeptonicaVersion, tesseract $TesseractVersion"
if ((Test-Path $stamp) -and ((Get-Content $stamp -Raw).Trim() -eq $wanted)) {
  Write-Host "Already built: $wanted in $prefix"
  exit 0
}

function Find-CMake {
  $onPath = Get-Command cmake -ErrorAction SilentlyContinue
  if ($onPath) { return $onPath.Source }
  $vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
  if (Test-Path $vswhere) {
    $vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    $bundled = Join-Path $vs "Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe"
    if (Test-Path $bundled) { return $bundled }
  }
  throw "CMake not found: install the Visual Studio C++ build tools (with CMake) or put cmake on PATH"
}

function Invoke-Checked([string] $exe, [string[]] $arguments) {
  & $exe @arguments
  if ($LASTEXITCODE -ne 0) { throw "$exe failed with exit code $LASTEXITCODE" }
}

$cmake = Find-CMake
$work = Join-Path ([System.IO.Path]::GetTempPath()) "petit-tesseract-build"
if (Test-Path $work) { Remove-Item -Recurse -Force $work }
New-Item -ItemType Directory -Force $work | Out-Null

Write-Host "Fetching sources ($wanted)..."
Invoke-Checked git @("clone", "-q", "--depth", "1", "--branch", $LeptonicaVersion, "https://github.com/DanBloomberg/leptonica.git", "$work\leptonica")
Invoke-Checked git @("clone", "-q", "--depth", "1", "--branch", $TesseractVersion, "https://github.com/tesseract-ocr/tesseract.git", "$work\tesseract")

$common = @(
  "-DCMAKE_INSTALL_PREFIX=$prefix",
  "-DCMAKE_PREFIX_PATH=$prefix",
  "-DBUILD_SHARED_LIBS=OFF",
  "-DSW_BUILD=OFF",
  "-DCMAKE_POLICY_DEFAULT_CMP0091=NEW",
  "-DCMAKE_MSVC_RUNTIME_LIBRARY=MultiThreadedDLL"  # same CRT as Rust's msvc target
)

Write-Host "Building Leptonica..."
Invoke-Checked $cmake (@("-S", "$work\leptonica", "-B", "$work\build-lept", "-A", "x64",
  "-DBUILD_PROG=OFF", "-DENABLE_ZLIB=OFF", "-DENABLE_PNG=OFF", "-DENABLE_GIF=OFF", "-DENABLE_JPEG=OFF",
  "-DENABLE_TIFF=OFF", "-DENABLE_WEBP=OFF", "-DENABLE_OPENJPEG=OFF") + $common)
Invoke-Checked $cmake @("--build", "$work\build-lept", "--config", "Release", "--target", "install", "--parallel")

Write-Host "Building Tesseract..."
Invoke-Checked $cmake (@("-S", "$work\tesseract", "-B", "$work\build-tess", "-A", "x64",
  "-DBUILD_TRAINING_TOOLS=OFF", "-DBUILD_TESTS=OFF", "-DDISABLE_ARCHIVE=ON", "-DDISABLE_CURL=ON",
  "-DDISABLE_TIFF=ON", "-DGRAPHICS_DISABLED=ON", "-DOPENMP_BUILD=OFF", "-DENABLE_LTO=OFF") + $common)
Invoke-Checked $cmake @("--build", "$work\build-tess", "--config", "Release", "--target", "install", "--parallel")

Set-Content -Path $stamp -Value $wanted -Encoding ascii
Remove-Item -Recurse -Force $work
Write-Host "Done: $prefix"
Get-ChildItem (Join-Path $prefix "lib") -Filter *.lib | ForEach-Object { "  {0}  {1:N1} MB" -f $_.Name, ($_.Length / 1MB) }
