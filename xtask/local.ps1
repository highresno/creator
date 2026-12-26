# Builds the program on his PC, for the update button and for setup.ps1 (docs/decisions/0021-built-on-his-pc.md).
#   local.ps1 -Folder <where the tools and what is built lie>
# It lies in the project, so that the way to build always fits what is built. Everything it fetches is put in that folder,
# except Rust, which has a place of its own. What is built is `video_app.exe` there.
param([Parameter(Mandatory)][string]$Folder)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
# He goes on working meanwhile. What is started from here gets the same.
(Get-Process -Id $PID).PriorityClass = 'BelowNormal'

$rust = '1.97.0-x86_64-pc-windows-gnu'
# The compiler for C, the linker and clang, in one packed file.
$tools = 'winlibs-x86_64-posix-seh-gcc-16.2.0-llvm-23.1.3-mingw-w64msvcrt-14.0.0-r3'
$tools_from = "https://github.com/brechtsanders/winlibs_mingw/releases/download/16.2.0posix-23.1.3-14.0.0-msvcrt-r3/$tools.zip"
$tools_sum = '20d9ad1f219e95c8f7c465b21a0e0b05840c631fc1dcc2d81b9c1ed4217189e6'
$library_from = 'https://github.com/highresno/creator/releases/download/build-experimental'

$source = Split-Path $PSScriptRoot
New-Item -ItemType Directory -Force $Folder | Out-Null
$Folder = (Resolve-Path $Folder).Path

# Unpacked beside its place and then moved: one that was cut off is never taken for a whole one.
function Get-Packed($name, $url, $sum) {
    $place = Join-Path $Folder $name
    if (Test-Path $place) { return $place }
    Write-Host "Fetching $name"
    $half = Join-Path $Folder 'half'
    if (Test-Path $half) { Remove-Item -Recurse -Force $half }
    New-Item -ItemType Directory $half | Out-Null
    $file = Join-Path $Folder 'half.packed'
    & curl.exe --fail --silent --show-error --location --retry 3 --output $file $url
    if ($LASTEXITCODE) { throw "$url could not be fetched" }
    if ($sum -and (Get-FileHash $file -Algorithm SHA256).Hash -ne $sum) { throw "$name is damaged" }
    & "$env:SystemRoot\System32\tar.exe" -xf $file -C $half
    if ($LASTEXITCODE) { throw "$name could not be unpacked" }
    Remove-Item $file
    Move-Item $half $place
    $place
}

$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
if (-not ((& rustup toolchain list) -match [regex]::Escape($rust))) {
    Write-Host "Fetching Rust $rust"
    & rustup toolchain install $rust --profile minimal --no-self-update
    if ($LASTEXITCODE) { throw 'Rust could not be fetched' }
}
$bin = Join-Path (Get-Packed 'tools' $tools_from $tools_sum) 'mingw64\bin'
# Its number is in one place, the same as for those who build it.
$library = [regex]::Match((Get-Content -Raw "$source\.cargo\config.toml"), 'ffmpeg-\d+').Value
$env:FFMPEG_DIR = Get-Packed $library "$library_from/library-$library.tar.gz"

$env:PATH = "$bin;$env:PATH"
$env:LIBCLANG_PATH = $bin
$env:RUSTUP_TOOLCHAIN = $rust
$env:CARGO_TARGET_DIR = Join-Path $Folder 'target'
Set-Location $source
& cargo xtask local
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Copy-Item (Join-Path $env:CARGO_TARGET_DIR 'x86_64-pc-windows-gnu\quick\video_app.exe') $Folder -Force
