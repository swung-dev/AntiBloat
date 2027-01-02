<#
.SYNOPSIS
Builds Hyper-Suite. The finished program is dist\HyperDesktop.exe.

.DESCRIPTION
Looks for Rust and Microsoft's C++ build tools first and says what is missing.

.PARAMETER Install
Installs what is missing with winget. Windows asks for permission.
.PARAMETER Test
Runs the tests before the build.
.PARAMETER Run
Starts the program afterwards.

.EXAMPLE
.\scripts\build.ps1 -Install -Run
#>
param([switch]$Install, [switch]$Test, [switch]$Run)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root

function Find-Cargo {
    $own = "$env:USERPROFILE\.cargo\bin"
    if (-not (Get-Command cargo -ErrorAction Ignore) -and (Test-Path "$own\cargo.exe")) { $env:PATH += ";$own" }
    [bool](Get-Command cargo -ErrorAction Ignore)
}
function Find-Tools {
    $where = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    (Test-Path $where) -and [bool](& $where -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath) -and (Test-Path "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\rc.exe")
}
$needs = @(
    @{ Name = 'Rust'; There = { Find-Cargo }; Get = @('install', '--exact', '--accept-source-agreements', '--id', 'Rustlang.Rustup') }
    @{ Name = "Microsoft's C++ build tools with the Windows SDK"; There = { Find-Tools }; Get = @('install', '--exact', '--accept-source-agreements', '--id', 'Microsoft.VisualStudio.2022.BuildTools', '--override', '--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended') }
)
foreach ($n in $needs) {
    if (& $n.There) { continue }
    if ($Install) { Write-Host "Installing $($n.Name)"; & winget @($n.Get) }
    if (-not (& $n.There)) {
        $line = ($n.Get | ForEach-Object { if ($_ -match ' ') { "`"$_`"" } else { $_ } }) -join ' '
        Write-Host "$($n.Name): missing. Run .\scripts\build.ps1 -Install, or this yourself:`n`n    winget $line`n" -ForegroundColor Yellow
        exit 1
    }
}

if ($Test) { cargo test --locked; if ($LASTEXITCODE) { exit 1 } }

# Messages about faults name the file they come from. Without the folders of whoever builds it
$sep = [string][char]0x1F
$env:CARGO_ENCODED_RUSTFLAGS = @('-C', 'target-feature=+crt-static',
    '--remap-path-prefix', "$(if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" })\registry\src=crates", '--remap-path-prefix', "$root=hyper-suite", '--remap-path-prefix', "$env:USERPROFILE=home") -join $sep
try { cargo build --release --locked } finally { Remove-Item Env:CARGO_ENCODED_RUSTFLAGS }
if ($LASTEXITCODE) { exit 1 }
New-Item dist -ItemType Directory -Force | Out-Null
Copy-Item target\release\HyperDesktop.exe dist\HyperDesktop.exe -Force
$f = Get-Item dist\HyperDesktop.exe
Write-Host ("`nDone: {0}, version {1}, {2:N1} MB" -f $f.FullName, $f.VersionInfo.ProductVersion, ($f.Length / 1MB)) -ForegroundColor Green
if ($Run) { Start-Process $f.FullName }
