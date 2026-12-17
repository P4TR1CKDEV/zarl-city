[CmdletBinding()]
param([string]$Dist = (Join-Path (Split-Path -Parent $PSScriptRoot) 'dist'))
$ErrorActionPreference = 'Stop'

$sums = Join-Path $Dist 'SHA256SUMS.txt'
$lines = @(Get-Content -LiteralPath $sums)
$assets = @()
foreach ($name in 'zarl-win64.zip', 'ZARL-Setup.exe', 'zarl-linux-x86_64.tar.gz') {
    $escaped = [regex]::Escape($name)
    $entries = @($lines -cmatch "(^|[ \t])\*?$escaped[ \t]*$")
    if ($entries.Count -eq 0 -and $name -ne 'zarl-win64.zip') { continue }
    if ($entries.Count -ne 1 -or $entries[0] -cnotmatch "^([0-9a-fA-F]{64})[ \t]+\*?$escaped[ \t]*$") {
        throw "Expected one SHA256SUMS.txt entry for $name."
    }
    $expected = $Matches[1]
    $path = Join-Path $Dist $name
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Missing $path" }
    if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $expected) {
        throw "SHA256SUMS.txt does not match $name."
    }
    $assets += $path
}
$assets += $sums
$assets | ForEach-Object { Split-Path -Leaf $_ }
