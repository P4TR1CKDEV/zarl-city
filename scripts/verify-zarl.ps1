[CmdletBinding()]
param([string]$Directory = (Join-Path (Split-Path -Parent $PSScriptRoot) 'dist'))
$ErrorActionPreference = 'Stop'
$source = Join-Path (Split-Path -Parent $PSScriptRoot) 'dist'
$lines = Get-Content -LiteralPath (Join-Path $source 'SHA256SUMS')
foreach ($line in $lines) {
    if ($line -notmatch '^([A-Fa-f0-9]{64})  (.+)$') { throw 'Malformed package manifest' }
    $expected = $Matches[1]
    $relative = $Matches[2]
    $path = Join-Path $Directory $relative
    if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $expected) {
        throw "Package hash mismatch for $relative"
    }
}
foreach ($name in @('zarl.exe', 'ZARL CITY.exe')) {
    $path = Join-Path $Directory $name
    $reader = [IO.BinaryReader]::new([IO.File]::OpenRead($path))
    try {
        if ($reader.ReadUInt16() -ne 0x5a4d) { throw "$name has no DOS header" }
        $reader.BaseStream.Position = 60
        $reader.BaseStream.Position = $reader.ReadUInt32()
        if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne 0x8664) {
            throw "$name is not an x64 PE"
        }
        $reader.BaseStream.Position += 18
        if ($reader.ReadUInt16() -ne 0x20b) { throw "$name is not PE32+" }
    } finally { $reader.Dispose() }
}
Write-Output "Verified both x64 executables and $($lines.Count) file hashes."
