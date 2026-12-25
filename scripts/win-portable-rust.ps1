<#
.SYNOPSIS
    Activates (and optionally initializes) a project-local portable Rust toolchain
    strictly under <ProjectRoot>\.tools\, without modifying global environment variables
    or user profile directories.

.USAGE
    . .\scripts\win-portable-rust.ps1              # Activate existing local toolchain
    . .\scripts\win-portable-rust.ps1 -Install     # Download rustup-init into .tools\ and install stable + rustfmt
#>

param(
    [switch]$Install
)

$ErrorActionPreference = "Stop"

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$ToolsRoot   = Join-Path $ProjectRoot ".tools"
$RustupHome  = Join-Path $ToolsRoot "rustup"
$CargoHome   = Join-Path $ToolsRoot "cargo"
$CargoBin    = Join-Path $CargoHome "bin"
$RustupInit  = Join-Path $ToolsRoot "rustup-init.exe"

New-Item -ItemType Directory -Force -Path $RustupHome, $CargoHome | Out-Null

# Scope strictly to the current PowerShell session
$env:RUSTUP_HOME = $RustupHome
$env:CARGO_HOME  = $CargoHome
if ($env:Path -notlike "*$CargoBin*") {
    $env:Path = "$CargoBin;$env:Path"
}

if ($Install) {
    if (-not (Test-Path (Join-Path $CargoBin "rustc.exe"))) {
        if (-not (Test-Path $RustupInit)) {
            Write-Host "Downloading rustup-init.exe into $ToolsRoot ..."
            Invoke-WebRequest `
                -Uri "https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe" `
                -OutFile $RustupInit
        }
        Write-Host "Installing portable Rust toolchain into $ToolsRoot (no PATH modification)..."
        & $RustupInit -y --no-modify-path --default-toolchain stable --profile minimal --component rustfmt,clippy
    } else {
        Write-Host "Portable Rust is already installed at $CargoBin"
    }
}

Write-Host "RUSTUP_HOME = $env:RUSTUP_HOME"
Write-Host "CARGO_HOME  = $env:CARGO_HOME"
if (Test-Path (Join-Path $CargoBin "rustc.exe")) {
    & (Join-Path $CargoBin "rustc.exe") --version
    & (Join-Path $CargoBin "cargo.exe") --version
    Write-Host "Ready! You can now run host unit tests: cd core; cargo test"
} else {
    Write-Host "Portable Rust not installed yet. Re-run with: . .\scripts\win-portable-rust.ps1 -Install"
}
