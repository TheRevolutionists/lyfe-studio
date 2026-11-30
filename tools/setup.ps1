# Clone the upstream open-source apps into upstream/ (shallow). Safe to re-run: existing clones are pulled.
$root = Split-Path $PSScriptRoot -Parent
$repos = @{
    "wordcraft" = "https://github.com/storytold/wordcraft.git"
    "pdfcraft"  = "https://github.com/storytold/pdfcraft.git"
    "filmcraft" = "https://github.com/storytold/filmcraft.git"
    "mailcraft" = "https://github.com/UCSLabs/mailcraft.git"
}
New-Item -ItemType Directory -Force "$root\upstream" | Out-Null
foreach ($name in $repos.Keys) {
    $dir = "$root\upstream\$name"
    if (Test-Path "$dir\.git") { git -C $dir pull --ff-only } else { git clone --depth 1 $repos[$name] $dir }
}
