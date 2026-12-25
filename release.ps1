<#
.SYNOPSIS
Builds AntiBloat and packs dist\AntiBloat-<version>.zip with its checksum.

.PARAMETER Publish
Makes a release on GitHub from it, with the text of this version from CHANGELOG.md. Commit and push first.
#>
param([switch]$Publish)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value
& "$PSScriptRoot\build.ps1"
if ($LASTEXITCODE) { throw 'The build has failed' }

$bytes = [IO.File]::ReadAllBytes("$PSScriptRoot\dist\AntiBloat.exe")
$mine = "\Users\$(Split-Path $env:USERPROFILE -Leaf)"
foreach ($e in [Text.Encoding]::ASCII, [Text.Encoding]::Unicode) { if ($e.GetString($bytes).Contains($mine)) { throw 'A folder of this PC is in the program' } }
if ((Get-Item dist\AntiBloat.exe).VersionInfo.ProductVersion -ne $version) { throw 'Cargo.toml and assets\antibloat.rc have different versions' }

if (Test-Path dist\AntiBloat) { Remove-Item dist\AntiBloat -Recurse }
New-Item dist\AntiBloat -ItemType Directory | Out-Null
Copy-Item dist\AntiBloat.exe dist\AntiBloat
(Get-Content 'package\READ ME.txt' -Raw -Encoding UTF8).Replace('{version}', $version) | Set-Content 'dist\AntiBloat\READ ME.txt' -Encoding UTF8 -NoNewline
Copy-Item LICENSE dist\AntiBloat\LICENSE.txt
Copy-Item THIRD-PARTY.md dist\AntiBloat\THIRD-PARTY.txt
$zip = "dist\AntiBloat-$version.zip"
if (Test-Path $zip) { Remove-Item $zip }
# Compress-Archive of Windows writes paths that other programs do not understand
& "$env:SystemRoot\System32\tar.exe" -a -c -f $zip -C dist AntiBloat
if ($LASTEXITCODE) { throw 'The zip could not be made' }
Remove-Item dist\AntiBloat -Recurse
$sum = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText("$PSScriptRoot\$zip.sha256", "$sum  AntiBloat-$version.zip`n")
"$zip`nSHA-256 $sum"

if ($Publish) {
    if (git status --porcelain) { throw 'There are changes that are not committed' }
    if (git log '@{u}..' --oneline) { throw 'There are commits that are not pushed' }
    $text = [regex]::Match((Get-Content CHANGELOG.md -Raw -Encoding UTF8), "(?ms)^## $([regex]::Escape($version))[^\n]*\n(.*?)(?=^## |\z)").Groups[1].Value.Trim()
    if (-not $text) { throw "CHANGELOG.md says nothing about $version" }
    $notes = New-TemporaryFile
    [IO.File]::WriteAllText($notes, "$text`n`n**Start:** unpack the zip anywhere and open ``AntiBloat.exe``. Windows may say `"Windows protected your PC`", as the file is not signed: *More info*, then *Run anyway*.`n`nSHA-256 of the zip: ``$sum``")
    gh release create "v$version" $zip "$zip.sha256" --title "AntiBloat $version" --notes-file $notes
    Remove-Item $notes
}
