param([ValidatePattern('^[a-zA-Z0-9-]+$')][string]$Edition = 'Graphite')
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$dist=Join-Path $root 'dist'
& "$PSScriptRoot/verify-zarl.ps1"
Add-Type -AssemblyName System.IO.Compression.FileSystem
$out=Join-Path $root ("release-" + $Edition.ToLowerInvariant())
New-Item -ItemType Directory -Force -Path $out | Out-Null
$assets=foreach($name in 'zarl-win64.zip',"ZARL-CITY-$Edition.zip"){
    $path=Join-Path $out $name
    $update=$name -eq 'zarl-win64.zip'
    $zip=[IO.Compression.ZipFile]::Open($path,'Create')
    try {
        foreach($line in Get-Content "$dist/SHA256SUMS"){
            $rel=$line.Substring(66).Replace('\','/')
            if($update -and $rel -notmatch '^(zarl\.exe$|ZARL CITY\.exe$|shader-replace/|LICENSE$|licenses/|scripts/get-runtimes.ps1$)'){continue}
            $entry=if($update -and $rel -eq 'ZARL CITY.exe'){'zarl-launcher.exe'}else{$rel}
            [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,"$dist/$rel",$entry,'Fastest') | Out-Null
        }
        if(!$update){[IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,"$dist/SHA256SUMS",'SHA256SUMS') | Out-Null}
    } finally {$zip.Dispose()}
    "$((Get-FileHash -LiteralPath $path).Hash)  $name"
}
$assets | Set-Content "$out/SHA256SUMS.txt" -Encoding ASCII
$assets

