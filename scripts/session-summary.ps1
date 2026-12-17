[CmdletBinding()]
param([string]$Log = (Join-Path $env:APPDATA 'app.zarl.city\logs\mobile-run.log'))
$ErrorActionPreference = 'Stop'
# Never include raw log data, paths, user names or mod names in the report.
$report = [ordered]@{
    MemorySamples = 0
    PeakSampledVramMiB = $null
    PeakSampledRamMiB = $null
    MinimumSystemFreeMiB = $null
    MinimumVramHeadroomMiB = $null
    HitchesOver250ms = 0
    LongestHitchMs = $null
    GpuFailureMessages = 0
    DiscardFixObserved = $false
}
$fields = @{
    card_mb = 'PeakSampledVramMiB'
    ram_mb = 'PeakSampledRamMiB'
    pc_ram_free_mb = 'MinimumSystemFreeMiB'
    min_headroom_mb = 'MinimumVramHeadroomMiB'
}
foreach ($raw in [IO.File]::ReadLines((Resolve-Path -LiteralPath $Log).ProviderPath)) {
    $line = $raw -replace '\x1b\[[0-9;]*m',''
    if ($line -match 'card memory summary') {
        $report.MemorySamples++
        foreach ($entry in $fields.GetEnumerator()) {
            if ($line -match ('\b' + $entry.Key + '=(\d+)')) {
                $value = [long]$Matches[1]
                $old = $report[$entry.Value]
                if ($null -eq $old -or ($entry.Value.StartsWith('Peak') -and $value -gt $old) -or
                    ($entry.Value.StartsWith('Minimum') -and $value -lt $old)) {
                    $report[$entry.Value] = $value
                }
            }
        }
    }
    if ($line -match 'hitch:.*\bdt_ms=(\d+(?:\.\d+)?)') {
        $dt = [double]::Parse($Matches[1], [Globalization.CultureInfo]::InvariantCulture)
        if ($dt -ge 250) {
            $report.HitchesOver250ms++
            if ($dt -gt $report.LongestHitchMs) { $report.LongestHitchMs = $dt }
        }
    }
    if ($line -match 'host GPU failure:|DXGI_ERROR_DEVICE_REMOVED') { $report.GpuFailureMessages++ }
    if ($line -match 'ZARL: initialized a discarded shared texture') { $report.DiscardFixObserved = $true }
}
[pscustomobject]$report | ConvertTo-Json
