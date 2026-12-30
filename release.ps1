<#
.SYNOPSIS
Builds Hyper and packs dist\Hyper-<version>.zip with its checksum.

.PARAMETER Publish
Makes a release on GitHub from it, with the text of this version from CHANGELOG.md. Commit and push first.
#>
param([switch]$Publish)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value
& "$PSScriptRoot\build.ps1"
if ($LASTEXITCODE) { throw 'The build has failed' }

$bytes = [IO.File]::ReadAllBytes("$PSScriptRoot\dist\HyperDesktop.exe")
$mine = "\Users\$(Split-Path $env:USERPROFILE -Leaf)"
foreach ($e in [Text.Encoding]::ASCII, [Text.Encoding]::Unicode) { if ($e.GetString($bytes).Contains($mine)) { throw 'A folder of this PC is in the program' } }
if ((Get-Item dist\HyperDesktop.exe).VersionInfo.ProductVersion -ne $version) { throw 'Cargo.toml and assets\hyper.rc have different versions' }

if (Test-Path dist\Hyper) { Remove-Item dist\Hyper -Recurse }
New-Item dist\Hyper -ItemType Directory | Out-Null
Copy-Item dist\HyperDesktop.exe dist\Hyper
(Get-Content 'package\READ ME.txt' -Raw -Encoding UTF8).Replace('{version}', $version) | Set-Content 'dist\Hyper\READ ME.txt' -Encoding UTF8 -NoNewline
Copy-Item LICENSE dist\Hyper\LICENSE.txt
Copy-Item THIRD-PARTY.md dist\Hyper\THIRD-PARTY.txt
$zip = "dist\Hyper-$version.zip"
if (Test-Path $zip) { Remove-Item $zip }
# Compress-Archive in Windows PowerShell 5.1 writes backslashes into the zip
& "$env:SystemRoot\System32\tar.exe" -a -c -f $zip -C dist Hyper
if ($LASTEXITCODE) { throw 'The zip could not be made' }
Remove-Item dist\Hyper -Recurse
$sum = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText("$PSScriptRoot\$zip.sha256", "$sum  Hyper-$version.zip`n")
"$zip`nSHA-256 $sum"

if ($Publish) {
    if (git status --porcelain) { throw 'There are changes that are not committed' }
    if (git log '@{u}..' --oneline) { throw 'There are commits that are not pushed' }
    $text = [regex]::Match((Get-Content CHANGELOG.md -Raw -Encoding UTF8), "(?ms)^## $([regex]::Escape($version))[^\n]*\n(.*?)(?=^## |\z)").Groups[1].Value.Trim()
    if (-not $text) { throw "CHANGELOG.md says nothing about $version" }
    $notes = New-TemporaryFile
    [IO.File]::WriteAllText($notes, "$text`n`n**Install:** unpack the zip and run ``HyperDesktop.exe``. It isn't signed, so SmartScreen will warn you: *More info* > *Run anyway*.`n`nSHA-256 of the zip: ``$sum``")
    gh release create "v$version" $zip "$zip.sha256" --title "Hyper $version" --notes-file $notes
    Remove-Item $notes
}
