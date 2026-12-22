# Builds Rust Explorer and its installer into dist\.
# Needs Rust (https://rustup.rs) and Inno Setup 6 or newer (https://jrsoftware.org/isinfo.php).
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$version = [regex]::Match((Get-Content -Raw "$root\Cargo.toml"), '(?m)^version = "([^"]+)"').Groups[1].Value
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "$root\target" }
$dist = "$root\dist"

$iscc = foreach ($place in "$env:LOCALAPPDATA\Programs", ${env:ProgramFiles(x86)}, $env:ProgramFiles) {
    Get-Item "$place\Inno Setup [67]\ISCC.exe" -ErrorAction SilentlyContinue
}
$iscc = $iscc | Select-Object -First 1 -ExpandProperty FullName
if (-not $iscc) { throw 'Inno Setup was not found. Get it from https://jrsoftware.org/isinfo.php' }

# crt-static: the program runs on PCs without the Visual C++ runtime.
# remap-path-prefix: keeps folder names from the PC that built it, such as the user name, out of the program.
$before = $env:CARGO_ENCODED_RUSTFLAGS
$env:CARGO_ENCODED_RUSTFLAGS = @(
    '-Ctarget-feature=+crt-static'
    "--remap-path-prefix=$env:USERPROFILE=home"
    "--remap-path-prefix=$root=rust-explorer"
    "--remap-path-prefix=$target=target"
) -join [char]0x1f
try {
    cargo build --release --locked --manifest-path "$root\Cargo.toml"
    if ($LASTEXITCODE) { throw 'The build failed.' }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $before
}

New-Item -ItemType Directory -Force $dist | Out-Null
& $iscc /Q "/DVersion=$version" "/DExe=$target\release\rust-explorer.exe" "/DOut=$dist" "$PSScriptRoot\rust-explorer.iss"
if ($LASTEXITCODE) { throw 'The installer could not be made.' }
Get-Item "$dist\RustExplorerSetup-$version.exe" | Select-Object Name, Length
