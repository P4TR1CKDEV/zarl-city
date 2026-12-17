[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$source = Join-Path $root 'dist'
$dest = Join-Path $HOME 'Documents\ZARL'
if (!(Test-Path -LiteralPath (Join-Path $dest 'ZARL CITY.exe') -PathType Leaf)) {
    throw 'Expected the previous ZARL CITY installation in Documents\ZARL.'
}
& (Join-Path $PSScriptRoot 'verify-zarl.ps1') -Directory $source
$files = @('zarl.exe','ZARL CITY.exe','ZARL_BUILD.md','SHA256SUMS')
foreach ($proc in Get-Process -Name 'ZARL CITY','zarl' -ErrorAction SilentlyContinue) {
    if ($proc.Path -in @((Join-Path $dest 'ZARL CITY.exe'),(Join-Path $dest 'zarl.exe'))) {
        throw "Close $($proc.ProcessName) before upgrading. No files have been changed."
    }
}
$backup = Join-Path $root ('rollback\' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Path $backup | Out-Null
foreach ($name in $files) {
    Copy-Item -LiteralPath (Join-Path $dest $name) -Destination $backup
}
Write-Output "Previous release backed up in $backup"
$changed = @()
try {
    foreach ($name in $files) {
        $changed += $name
        Copy-Item -LiteralPath (Join-Path $source $name) -Destination $dest -Force
    }
    & (Join-Path $PSScriptRoot 'verify-zarl.ps1') -Directory $dest
} catch {
    foreach ($name in $changed) {
        Copy-Item -LiteralPath (Join-Path $backup $name) -Destination $dest -Force -ErrorAction Continue
    }
    throw
}
