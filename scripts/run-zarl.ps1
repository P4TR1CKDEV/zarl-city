[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$release = Join-Path (Split-Path -Parent $PSScriptRoot) 'dist'
$launcher = Join-Path $release 'ZARL CITY.exe'
$engine = Join-Path $release 'zarl.exe'
foreach ($file in @($launcher, $engine)) {
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) {
        throw "The ZARL CITY release is missing $file."
    }
}
Start-Process -FilePath $launcher -WorkingDirectory $release
