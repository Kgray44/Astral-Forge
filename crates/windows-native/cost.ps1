# Passive release observations only. Run in a quiet window without other benchmarks.
# Each output is a small aggregate. No raw counters or user identifiers.
param([ValidateRange(1,5)][int]$Passes=3)
$ErrorActionPreference='Stop'
# Single outer controller. Initial ownership only, never join an existing lease.
$created = $false
$lease = [System.Threading.Mutex]::new($true, 'Global\AstralForge.Qualification.v1', [ref]$created)
if (!$created) {
    $lease.Dispose()
    throw 'Qualification slot unavailable.'
}
try {
$guard=Join-Path $env:LOCALAPPDATA 'AeroStorageWatch\ReserveGuard.ps1'
$exe=Join-Path $PSScriptRoot 'target\release\astral-windows.exe'
if (!(Test-Path -LiteralPath $exe)) { throw 'Build the locked release first.' }
function Test-OtherWork {
    $active = Get-Process -Name cargo,rustc,cl,link,msbuild,ninja,cmake,esbuild,astral-forge,astral-windows,prime95,furmark,3dmark,crucible,winSAT -ErrorAction SilentlyContinue
    return [bool]$active
}
function Test-StorageBudget {
    if (Test-Path -LiteralPath $guard) {
        powershell.exe -NoProfile -File $guard -EstimatedCBytes 16777216 -EstimatedDBytes 0 | Out-Host
        if ($LASTEXITCODE) { throw 'Storage reserve reached.' }
    }
}
Test-StorageBudget
$dir=Join-Path $PSScriptRoot "captures\cost-$([guid]::NewGuid())"
New-Item -ItemType Directory -Path $dir | Out-Null
Write-Output $dir
$watch=[Diagnostics.Stopwatch]::StartNew()
foreach ($pass in 1..$Passes) {
    foreach ($group in 'core','memory','network','disk','power','process','thread','gpu','events','display','audio','inventory') {
        if ($watch.Elapsed.TotalSeconds -gt 170) { throw 'Quiet-window deadline reached.' }
        while (Test-OtherWork) {
            if ($watch.Elapsed.TotalSeconds -gt 170) { throw 'Quiet-window deadline reached.' }
            Start-Sleep -Seconds 2
        }
        $samples=if ($group -in 'core','network','disk','process','thread','gpu') {2} else {1}
        $ms=if ($group -in 'process','thread','gpu') {2000} else {1000}
        $argv=@('summary',$group,"$samples")
        if ($samples -gt 1) { $argv+="$ms" }
        $path=Join-Path $dir "$pass-$group.json"
        $p=Start-Process -FilePath $exe -ArgumentList $argv -PassThru -WindowStyle Hidden -RedirectStandardOutput $path
        try {
            $busy=$false
            $t=[Diagnostics.Stopwatch]::StartNew()
            while (!$p.WaitForExit(200)) {
                if ($t.Elapsed.TotalSeconds -gt 25 -or
                    (Get-Process -Name cargo,rustc,cl,link,msbuild,ninja,cmake,esbuild,astral-forge,prime95,furmark,3dmark,crucible,winSAT -ErrorAction SilentlyContinue)) {
                    $busy=$true
                    break
                }
            }
            if (!$busy) { $p.WaitForExit() }
            if ($busy -or $p.ExitCode -ne 0 -or (Test-OtherWork)) {
                Write-Output "Excluded $pass $group (interrupted or busy)"
            } else {
                Write-Output "Observed $pass $group"
                Add-Content -LiteralPath (Join-Path $dir 'accepted.jsonl') -Value (Get-Content -LiteralPath $path -Raw).Trim()
            }
        } finally {
            if (!$p.HasExited) { $p.Kill(); $p.WaitForExit() }
            $p.Dispose()
        }
    }
}
} finally {
    try { $lease.ReleaseMutex() } finally { $lease.Dispose() }
}
