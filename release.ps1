# Builds AntiBloat and packs it: dist\AntiBloat.exe and dist\AntiBloat-<version>.zip.
# With -Publish the zip also becomes a release on GitHub, with the text of this version from CHANGELOG.md. Commit and push first.
param([switch]$Publish)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (-not (Get-Command cargo -ErrorAction Ignore)) { $env:PATH += ";$env:USERPROFILE\.cargo\bin" }
$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value

# Messages about faults name the file they come from. Without the folders of whoever has built it
$sep = [string][char]0x1F
$env:CARGO_ENCODED_RUSTFLAGS = @('-C', 'target-feature=+crt-static',
    '--remap-path-prefix', "$env:USERPROFILE\.cargo\registry\src=crates", '--remap-path-prefix', "$PSScriptRoot=antibloat", '--remap-path-prefix', "$env:USERPROFILE=home") -join $sep
try { cargo build --release } finally { Remove-Item Env:CARGO_ENCODED_RUSTFLAGS }
if ($LASTEXITCODE) { throw 'The build has failed' }
$exe = "target\release\AntiBloat.exe"
$name = Split-Path $env:USERPROFILE -Leaf
$bytes = [IO.File]::ReadAllBytes("$PSScriptRoot\$exe")
foreach ($e in [Text.Encoding]::ASCII, [Text.Encoding]::Unicode) { if ($e.GetString($bytes).Contains("\Users\$name")) { throw 'A folder of this PC is in the program' } }

New-Item dist\AntiBloat -ItemType Directory -Force | Out-Null
Copy-Item $exe dist\AntiBloat.exe -Force
Copy-Item $exe dist\AntiBloat\AntiBloat.exe -Force
(Get-Content 'package\READ ME.txt' -Raw -Encoding UTF8).Replace('{version}', $version) | Set-Content 'dist\AntiBloat\READ ME.txt' -Encoding UTF8 -NoNewline
Copy-Item LICENSE 'dist\AntiBloat\LICENSE.txt' -Force
Copy-Item THIRD-PARTY.md 'dist\AntiBloat\THIRD-PARTY.txt' -Force
$zip = "dist\AntiBloat-$version.zip"
if (Test-Path $zip) { Remove-Item $zip }
# Compress-Archive of Windows writes paths that other programs do not understand
& "$env:SystemRoot\System32\tar.exe" -a -c -f $zip -C dist AntiBloat
if ($LASTEXITCODE) { throw 'The zip could not be made' }
"$zip  $((Get-FileHash dist\AntiBloat.exe).Hash)"

if ($Publish) {
    if (git status --porcelain) { throw 'There are changes that are not committed' }
    $text = [regex]::Match((Get-Content CHANGELOG.md -Raw -Encoding UTF8), "(?ms)^## $([regex]::Escape($version))[^\n]*\n(.*?)(?=^## |\z)").Groups[1].Value.Trim()
    if (-not $text) { throw "CHANGELOG.md says nothing about $version" }
    $notes = New-TemporaryFile
    [IO.File]::WriteAllText($notes, $text)
    gh release create "v$version" $zip --title "AntiBloat $version" --notes-file $notes
    Remove-Item $notes
}
