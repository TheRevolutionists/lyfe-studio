# Build the launcher and the four apps in release mode. Apps share target/ so common crates build once.
# Usage: .\tools\build.ps1            (everything)
#        .\tools\build.ps1 lyfe-pdf   (one app)
param([string[]]$Only)
$ErrorActionPreference = "Stop"
# "-Only a,b" through powershell -File arrives as one string; split it.
$Only = @($Only | ForEach-Object { $_ -split "," } | Where-Object { $_ })
$root = Split-Path $PSScriptRoot -Parent
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "$root\target"
# Keep this computer's folder names (and so the Windows user name) out of the published programs.
# CARGO_ENCODED_RUSTFLAGS separates flags with 0x1F, so paths with spaces ("Lyfe Studio") survive.
$env:CARGO_ENCODED_RUSTFLAGS = (@(
    "--remap-path-prefix=$root=/lyfe-studio",
    "--remap-path-prefix=$env:USERPROFILE\.cargo=/cargo",
    "--remap-path-prefix=$env:USERPROFILE\.rustup=/rustup",
    "--remap-path-prefix=$env:USERPROFILE=/home"
) -join [char]0x1f)
# The same for C code some crates compile with MSVC (aws-lc's __FILE__ strings): trim the profile folder.
$env:CFLAGS = "/d1trimfile:$env:USERPROFILE\"
$env:CXXFLAGS = $env:CFLAGS
$apps = @(
    @{ id = "lyfe-synch"; pkg = "lyfe-synch" },
    @{ id = "lyfe-write"; pkg = "wordcraft" },
    @{ id = "lyfe-sheets"; pkg = "gridcraft" },
    @{ id = "lyfe-slides"; pkg = "deckcraft" },
    @{ id = "lyfe-photo"; pkg = "photocraft" },
    @{ id = "lyfe-pdf";   pkg = "pdfcraft" },
    @{ id = "lyfe-film";  pkg = "filmcraft" },
    @{ id = "lyfe-mail";  pkg = "mailcraft" },
    @{ id = "lyfe-music"; pkg = "soundcraft" }
)
if (-not $Only -or $Only -contains "launcher") {
    Write-Host "== Lyfe Studio launcher"
    Push-Location "$root\launcher"; $env:CARGO_TARGET_DIR = "$root\launcher\target"
    cargo build --release; if ($LASTEXITCODE) { throw "launcher build failed" }
    $env:CARGO_TARGET_DIR = "$root\target"; Pop-Location
}
foreach ($a in $apps) {
    if ($Only -and -not ($Only -contains $a.id)) { continue }
    Write-Host "== $($a.id)"
    Push-Location "$root\apps\$($a.id)"
    cargo build --release -p $a.pkg; if ($LASTEXITCODE) { Pop-Location; throw "$($a.id) build failed" }
    Pop-Location
}
