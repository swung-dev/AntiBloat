<#
.SYNOPSIS
Builds Hyper-Suite and packs dist\Hyper-Suite-<version>.zip with its checksum. The newest release of hCord goes in as well.

.PARAMETER Publish
Makes a release on GitHub from it, with the text of this version from CHANGELOG.md. Commit and push first.
#>
param([switch]$Publish)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value
& "$PSScriptRoot\build.ps1"
if ($LASTEXITCODE) { throw 'The build has failed' }

$bytes = [IO.File]::ReadAllBytes("$root\dist\HyperDesktop.exe")
$mine = "\Users\$(Split-Path $env:USERPROFILE -Leaf)"
foreach ($e in [Text.Encoding]::ASCII, [Text.Encoding]::Unicode) { if ($e.GetString($bytes).Contains($mine)) { throw 'A folder of this PC is in the program' } }
if ((Get-Item dist\HyperDesktop.exe).VersionInfo.ProductVersion -ne $version) { throw 'Cargo.toml and assets\hyper.rc have different versions' }

if (Test-Path dist\Hyper-Suite) { Remove-Item dist\Hyper-Suite -Recurse }
New-Item dist\Hyper-Suite -ItemType Directory | Out-Null
Copy-Item dist\HyperDesktop.exe dist\Hyper-Suite
(Get-Content 'scripts\READ ME.txt' -Raw -Encoding UTF8).Replace('{version}', $version) -replace "`r?`n", "`r`n" | Set-Content 'dist\Hyper-Suite\READ ME.txt' -Encoding UTF8 -NoNewline
Copy-Item LICENSE dist\Hyper-Suite\LICENSE.txt
Copy-Item docs\THIRD-PARTY.md dist\Hyper-Suite\THIRD-PARTY.txt

# hCord is a project of its own under the GPL. `install` puts it in its place
$cord = 'swung-dev/hCord'
$tag = gh release view --repo $cord --json tagName --jq .tagName
if ($LASTEXITCODE -or $tag -notmatch '^v\d+\.\d+\.\d+$') { throw "$cord has no release" }
$to = "$root\dist\Hyper-Suite\hCord"
gh release download $tag --repo $cord --pattern hcord.exe --pattern hcord.dll --dir $to
if ($LASTEXITCODE) { throw 'hCord could not be downloaded' }
foreach ($a in gh api "repos/$cord/releases/tags/$tag" --jq '.assets[] | [.name, .digest] | @tsv') {
    $name, $digest = $a -split "`t"
    if ((Test-Path "$to\$name") -and "sha256:$((Get-FileHash "$to\$name" -Algorithm SHA256).Hash)" -ne $digest) { throw "$name is not what the release of hCord names" }
}
[IO.File]::WriteAllText("$to\version.txt", $tag.Substring(1))
[IO.File]::WriteAllText("$to\LICENSE.txt", ((gh api "repos/$cord/contents/LICENSE?ref=$tag" -H 'Accept: application/vnd.github.raw') -join "`r`n"))
[IO.File]::WriteAllText("$to\READ ME.txt", "hCord $($tag.Substring(1)) is a program of its own, under the GNU General Public License 3 or later (LICENSE.txt).`r`nIts source: https://github.com/$cord/tree/$tag`r`n`r`nHyperDesktop.exe puts these files in place when you install it. They do nothing on their own.`r`n")
$zip = "dist\Hyper-Suite-$version.zip"
if (Test-Path $zip) { Remove-Item $zip }
# Compress-Archive in Windows PowerShell 5.1 writes backslashes into the zip
& "$env:SystemRoot\System32\tar.exe" -a -c -f $zip -C dist Hyper-Suite
if ($LASTEXITCODE) { throw 'The zip could not be made' }
Remove-Item dist\Hyper-Suite -Recurse
$sum = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText("$root\$zip.sha256", "$sum  Hyper-Suite-$version.zip`n")
"$zip`nSHA-256 $sum"

if ($Publish) {
    if (git status --porcelain) { throw 'There are changes that are not committed' }
    if (git log '@{u}..' --oneline) { throw 'There are commits that are not pushed' }
    $text = [regex]::Match((Get-Content CHANGELOG.md -Raw -Encoding UTF8), "(?ms)^## $([regex]::Escape($version))[^\n]*\n(.*?)(?=^## |\z)").Groups[1].Value.Trim()
    if (-not $text) { throw "CHANGELOG.md says nothing about $version" }
    $notes = New-TemporaryFile
    [IO.File]::WriteAllText($notes, "$text`n`n**Install:** compare the checksum, unpack the zip and run ``HyperDesktop.exe``. The program is not signed, so Windows warns about it: *More info*, *Run anyway*.`n`nSHA-256 of the zip: ``$sum`` (``Get-FileHash Hyper-Suite-$version.zip``)")
    gh release create "v$version" $zip "$zip.sha256" --title "Hyper-Suite $version" --notes-file $notes
    Remove-Item $notes
}
