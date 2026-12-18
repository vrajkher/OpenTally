# PowerShell 7, local isolated Rust GNU toolchain and DuckDB 1.4.4 x64.
$ErrorActionPreference='Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$root="$PWD\.kiri-cache\native"
$env:CARGO_HOME="$root\cargo"
$env:RUSTUP_HOME="$root\rustup"
$env:DUCKDB_LIB_DIR="$root\duck"
$toolchain="$root\rustup\toolchains\stable-x86_64-pc-windows-gnu\bin"
$env:PATH="$root\mingw64\bin;$toolchain;$root\duck;$env:PATH"
$env:CARGO_PROFILE_RELEASE_OPT_LEVEL='1'
$env:CARGO_BUILD_JOBS=4
if(!(Test-Path "$root\duck\duckdb.dll")){throw "Install DuckDB 1.4.4 x64 in $root\duck first"}
if(!(Test-Path "$root\duck\libduckdb.a")){Copy-Item "$root\duck\duckdb.lib" "$root\duck\libduckdb.a"}
cargo build --release --locked --no-default-features --bin ot-desktop --bin ot
if($LASTEXITCODE){throw "Build failed"}
Copy-Item "$root\duck\duckdb.dll",fixtures/book100000.json target/release
cargo test --release --locked --no-default-features
if($LASTEXITCODE){throw "Rust tests failed"}
& .\target\release\ot.exe self-test
if($LASTEXITCODE){throw "Accounting test failed"}
& "$PSScriptRoot\windows-rea.ps1"
& "$PSScriptRoot\windows-masters.ps1"