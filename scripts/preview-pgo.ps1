# Isolated developer workflow. Never installs over the release engine.
[CmdletBinding()]
param([ValidateSet('Check','Instrument','Optimize')][string]$Mode='Check',
      [string]$Profdata, [ValidateRange(1,32)][int]$Jobs=4)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$target='x86_64-pc-windows-msvc'
$work=Join-Path $root 'target/preview-pgo'
$raw=Join-Path $work 'samples'
$merged=Join-Path $work 'game.profdata'
Push-Location $root
$oldFlags=$env:CARGO_ENCODED_RUSTFLAGS
$oldId=$env:ZARL_BUILD_ID
try {
    $sysroot=rustc --print sysroot
    if ($LASTEXITCODE) { throw 'Rust toolchain unavailable' }
    if (!$Profdata) { $Profdata=Join-Path $sysroot "lib/rustlib/$target/bin/llvm-profdata.exe" }
    $head=git rev-parse HEAD
    if ($LASTEXITCODE) { throw 'Run in the ZARL repository' }
    if ($Mode -eq 'Check') {
        [pscustomobject]@{Source=$head; Tool=$Profdata; Available=(Test-Path -LiteralPath $Profdata); Samples=$raw}
        return
    }
    if (!(Test-Path -LiteralPath $Profdata -PathType Leaf)) { throw 'Provide -Profdata from the same LLVM release as rustc -vV.' }
    if (git status --porcelain --untracked-files=no) { throw 'Use a clean tracked checkout for both builds.' }
    $env:ZARL_BUILD_ID="pgo-local-$Mode"
    $flags='-Ctarget-cpu=skylake'
    if ($Mode -eq 'Instrument') {
        if (Test-Path -LiteralPath $raw) { throw 'Archive the existing samples before starting a new training run.' }
        New-Item -ItemType Directory -Path $raw -Force | Out-Null
        $head | Set-Content (Join-Path $work 'commit') -Encoding ASCII
        $flags+=[string][char]31 + "-Cprofile-generate=$raw"
    } else {
        if ((Get-Content (Join-Path $work 'commit')) -ne $head) { throw 'Training revision differs from checkout' }
        if (!(Get-ChildItem $raw -Filter '*.profraw' -File)) { throw 'Collect a gameplay route before optimizing.' }
        & $Profdata merge -o $merged $raw
        if ($LASTEXITCODE) { throw 'Could not merge gameplay samples' }
        $flags+=[string][char]31 + "-Cprofile-use=$merged"
    }
    $env:CARGO_ENCODED_RUSTFLAGS=$flags
    $out=Join-Path $work $Mode
    cargo build --locked --release --target $target --target-dir $out -p larp -j $Jobs
    if ($LASTEXITCODE) { throw 'PGO build failed' }
    Write-Output (Join-Path $out "$target/release/zarl.exe")
    if ($Mode -eq 'Instrument') {
        Write-Output "Set LLVM_PROFILE_FILE=$raw\%m-%p.profraw in the test process environment. Run the route and exit normally."
    }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS=$oldFlags
    $env:ZARL_BUILD_ID=$oldId
    Pop-Location
}
