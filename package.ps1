param(
    [string] $Ffmpeg = (Get-Command ffmpeg.exe -ErrorAction Stop).Source,
    [switch] $SkipBuild,
    [switch] $NoZip
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
$out = Join-Path $root 'Reclip-Rust'
$legal = Join-Path $out 'licenses'
$tools = Join-Path $out 'tools'
$ffroot = Split-Path (Split-Path $Ffmpeg)
foreach ($name in @("LICENSE","README.txt")) {
    if (!(Test-Path -LiteralPath (Join-Path $ffroot $name))) {
        throw "Expected a Gyan FFmpeg distribution with its license and source reference."
    }
}
if (!$SkipBuild) {
    cargo build --locked --release --manifest-path (Join-Path $PSScriptRoot 'Cargo.toml')
    if ($LASTEXITCODE) { throw "Build failed" }
}
New-Item -Force -ItemType Directory $tools,$legal | Out-Null
Copy-Item (Join-Path $PSScriptRoot 'target\release\reclip.exe') (Join-Path $out 'Reclip.exe') -Force
Copy-Item (Join-Path $PSScriptRoot 'README.ro.md') (Join-Path $out 'Instructiuni.txt') -Force
Copy-Item (Join-Path $PSScriptRoot 'README.md') (Join-Path $out 'Instructions.txt') -Force
Copy-Item $Ffmpeg (Join-Path $tools 'ffmpeg.exe') -Force
Copy-Item (Join-Path $ffroot 'LICENSE') (Join-Path $legal 'FFmpeg-GPLv3.txt') -Force
Copy-Item (Join-Path $ffroot 'README.txt') (Join-Path $legal 'FFmpeg-source-and-config.txt') -Force

$cargoRoot = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$lock = Get-Content (Join-Path $PSScriptRoot 'Cargo.lock') -Raw
$notices = New-Object System.Text.StringBuilder
foreach ($pkg in [regex]::Matches($lock,'(?m)^name = "([^"]+)"\s+version = "([^"]+)"')) {
    $id = $pkg.Groups[1].Value + '-' + $pkg.Groups[2].Value
    $dir = Get-Item (Join-Path $cargoRoot "registry\src\*\$id") -ErrorAction SilentlyContinue | Select-Object -First 1
    if (!$dir) { continue }
    [void]$notices.AppendLine($id)
    foreach ($file in Get-ChildItem -LiteralPath $dir.FullName -File -Filter 'LICENSE*') {
        [void]$notices.AppendLine([IO.File]::ReadAllText($file.FullName))
    }
}
if ($notices.Length -lt 10000) { throw 'Missing package notices' }
[IO.File]::WriteAllText((Join-Path $legal 'Rust-components.txt'),$notices.ToString())
$rustRoot = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $HOME '.rustup' }
$doc = Get-Item (Join-Path $rustRoot 'toolchains\stable-x86_64-pc-windows-gnu\share\doc\rust') -ErrorAction SilentlyContinue
if ($doc) { Copy-Item (Join-Path $doc.FullName 'COPYRIGHT-library.html') $legal -Force }
if (!$NoZip) {
    $zip = Join-Path $root 'Reclip-Rust-Windows10-x64.zip'
    $sources = Join-Path $root 'Reclip-Rust-source.zip'
    # Explicit file lists keep local clips, logs and build caches out of releases.
    tar.exe -a -cf $zip -C $root Reclip-Rust/Reclip.exe Reclip-Rust/Instructiuni.txt Reclip-Rust/Instructions.txt Reclip-Rust/tools/ffmpeg.exe Reclip-Rust/licenses
    if ($LASTEXITCODE) { throw 'Could not package the application' }
    $project = Split-Path $PSScriptRoot -Leaf
    tar.exe -a -cf $sources -C $root "$project/src" "$project/assets" "$project/build.rs" "$project/Cargo.toml" "$project/Cargo.lock" "$project/README.md" "$project/README.ro.md" "$project/DEVELOPMENT.md" "$project/package.ps1"
    if ($LASTEXITCODE) { throw 'Could not package the source' }
    Get-FileHash -Path $zip,$sources -Algorithm SHA256
}
