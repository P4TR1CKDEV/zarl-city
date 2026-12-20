[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$dist = Join-Path $root 'dist'
$files = @{
    'zarl.exe' = 'target\release\zarl.exe'
    'ZARL CITY.exe' = 'launcher\src-tauri\target\release\larp-launcher.exe'
}
foreach ($item in $files.Values) {
    if (!(Test-Path -LiteralPath (Join-Path $root $item) -PathType Leaf)) { throw "Build missing $item" }
}
foreach ($item in @('D3D12\D3D12Core.dll','dlss\nvngx_dlss.dll','streamline\sl.interposer.dll',
    'fsr\amd_fidelityfx_framegeneration_dx12.dll','xess\libxess.dll','SDL3.dll')) {
    if (!(Test-Path -LiteralPath (Join-Path $dist $item) -PathType Leaf)) { throw "Runtime missing $item" }
}
$shaders = Get-ChildItem -LiteralPath (Join-Path $dist 'shader-replace') -Recurse -File
if ($shaders.Count -ne 182) { throw 'Verify the ZARL v0.7.6 shader package' }
foreach ($name in $files.Keys) {
    Copy-Item -LiteralPath (Join-Path $root $files[$name]) -Destination (Join-Path $dist $name)
}
Copy-Item -LiteralPath (Join-Path $root 'docs\PREVIEW_080.md') -Destination $dist
Copy-Item -LiteralPath (Join-Path $root 'docs\ZARL_BUILD.md') -Destination $dist
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'session-summary.ps1') -Destination (Join-Path $dist 'scripts')
$manifest = Get-ChildItem -LiteralPath $dist -Recurse -File |
    Where-Object { $_.Name -notin @('SHA256SUMS','.zarl-install.lock') } |
    Sort-Object FullName | ForEach-Object {
        $hash = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash
        "$hash  $($_.FullName.Substring($dist.Length + 1))"
    }
$manifest | Set-Content -LiteralPath (Join-Path $dist 'SHA256SUMS') -Encoding ASCII
