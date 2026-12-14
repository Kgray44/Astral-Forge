# Run from a private, local checkout with PowerShell 7. Keep the output local.
# Use the packaged T0 worker for each group. Never launch the Phase 1 UI here.
$ErrorActionPreference = 'Stop'
# Single outer controller. Initial ownership only, never join an existing lease.
$created = $false
$lease = [System.Threading.Mutex]::new($true, 'Global\AstralForge.Qualification.v1', [ref]$created)
if (!$created) {
    $lease.Dispose()
    throw 'Qualification slot unavailable.'
}
try {
$exe=Join-Path $PSScriptRoot 'target\release\astral-windows.exe'
if (!(Test-Path -LiteralPath $exe)) { throw 'Build the locked release first.' }
if (Get-Process -Name astral-forge,astral-windows -ErrorAction SilentlyContinue) { throw 'Another collector is running.' }
$guard=Join-Path $env:LOCALAPPDATA 'AeroStorageWatch\ReserveGuard.ps1'
if (Test-Path -LiteralPath $guard) {
    powershell.exe -NoProfile -File $guard -EstimatedCBytes 536870912 -EstimatedDBytes 0 | Out-Host
    if ($LASTEXITCODE) { throw 'Storage reserve reached.' }
}
$dir=Join-Path $PSScriptRoot "captures\windows-$([guid]::NewGuid())"
New-Item -ItemType Directory -Path $dir | Out-Null
Write-Output $dir
$watch=[Diagnostics.Stopwatch]::StartNew()
$reports = foreach ($group in 'explore','core','memory','network','power','disk','inventory','display','audio','events','process','thread','gpu') {
    if ($watch.Elapsed.TotalSeconds -gt 185) { throw 'Inspection deadline reached.' }
    $file=Join-Path $dir "$group.jsonl"
    $n=if ($group -in 'core','network','disk','process','thread','gpu') {2} else {1}
    $argv=if ($group -eq 'explore') { @('explore') } else { @('capture',$group,"$n") }
    $p=Start-Process -FilePath $exe -ArgumentList $argv -PassThru -WindowStyle Hidden -RedirectStandardOutput $file
    try {
        if (!$p.WaitForExit(40000)) {
            [ordered]@{group=$group;fault='timeout'}
            continue
        }
        $p.WaitForExit()
        if ($p.ExitCode) {
            [ordered]@{group=$group;fault='worker failed';exit=$p.ExitCode}
            continue
        }
        $lines=Get-Content -LiteralPath $file -Encoding utf8
        if ($group -eq 'explore') {
            $discovery=$lines | ConvertFrom-Json -AsHashtable
            $families=foreach ($f in $discovery.families) {
                [ordered]@{family=$f.object;counters=$f.counters.Count;instances=$f.instances.Count;error=$f.error}
            }
            [ordered]@{group=$group;truncated=$discovery.truncated;definitions=$discovery.counter_count;families=$families}
            continue
        }
        $catalog=($lines[0]|ConvertFrom-Json -AsHashtable).body.Catalog
        $health=($lines[-1]|ConvertFrom-Json -AsHashtable).body.Health
        $tally=@{}
        if ($lines.Count -gt 2) {
            $last=($lines[-2]|ConvertFrom-Json -AsHashtable).body.Batch
            foreach ($s in $last.samples) { $tally[$s.quality]++ }
        }
        [ordered]@{group=$group;metrics=$catalog.metrics.Count;devices=$catalog.devices.Count;last=$tally;health=$health}
    } finally {
        if (!$p.HasExited) { $p.Kill($true); $p.WaitForExit() }
        $p.Dispose()
    }
}
ConvertTo-Json -InputObject $reports -Depth 8 | Set-Content -LiteralPath (Join-Path $dir 'coverage.json') -Encoding utf8NoBOM
if ($reports | Where-Object { $_.fault -or $_.truncated }) { throw 'Partial capture. Inspect coverage.json.' }
} finally {
    try { $lease.ReleaseMutex() } finally { $lease.Dispose() }
}
