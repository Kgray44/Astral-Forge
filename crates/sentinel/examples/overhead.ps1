# From the crate directory after a guarded debug build of the observe example.
param([Parameter(Mandatory)][string]$OutputDirectory, [ValidateRange(1,3)][int]$Pairs=3)
$ErrorActionPreference = 'Stop'
$guard = Join-Path $env:LOCALAPPDATA 'AeroStorageWatch\ReserveGuard.ps1'
& powershell.exe -NoProfile -File $guard -EstimatedCBytes 16777216 -EstimatedDBytes 0
if ($LASTEXITCODE -ne 0) { throw 'Storage unavailable' }
$exe = (Resolve-Path -LiteralPath '.\target\debug\examples\observe.exe').Path
$dir = (New-Item -Path $OutputDirectory -ItemType Directory).FullName
function Test-ObservationWindow {
    $build = Get-Process -Name cargo,rustc,cl,link,msbuild,ninja,cmake,cc1,benchmark,astral-forge,sentinel-check -ErrorAction SilentlyContinue
    $other = Get-CimInstance Win32_Process -Filter "Name='node.exe' or Name='python.exe' or Name='dotnet.exe'" |
        Where-Object { $_.CommandLine -match '(?i)(\bbuild\b|benchmark|probe[/\\](lab|cost)|\bwebpack\b|esbuild|\btsc\b)' }
    return !($build -or $other)
}
$pass = 0
$modes = @('idle','sample','sample','idle','idle','sample')[0..(2*$Pairs-1)]
$session = [Diagnostics.Stopwatch]::StartNew()
for ($attempt=1; $attempt -le 24 -and $pass -lt $modes.Length; $attempt++) {
    while (!(Test-ObservationWindow) -and $session.Elapsed.TotalSeconds -lt 100) {
        Start-Sleep -Seconds 2
    }
    if ($session.Elapsed.TotalSeconds -ge 100) { break }
    $mode = $modes[$pass]
    $base = Join-Path $dir "$attempt-$mode"
    $process = Start-Process -FilePath $exe -ArgumentList "--$mode" -WindowStyle Hidden -PassThru -RedirectStandardOutput "$base.json" -RedirectStandardError "$base.log"
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $rss = 0
    $handles = 0
    $cpu = 0
    $overlap = $false
    while (!$process.WaitForExit(200)) {
        if ($timer.Elapsed.TotalSeconds -ge 12) {
            $process.Kill()
            $process.WaitForExit()
            throw 'Observation deadline exceeded'
        }
        if (Get-Process -Name cargo,rustc,cl,link,msbuild,ninja,cmake,benchmark,sentinel-check -ErrorAction SilentlyContinue) {
            $overlap = $true
            if (!$process.HasExited) { $process.Kill() }
            break
        }
        $process.Refresh()
        if (!$process.HasExited) {
            $rss = [Math]::Max([long]$rss, $process.WorkingSet64)
            $handles = [Math]::Max([int]$handles, $process.HandleCount)
            $cpu = $process.TotalProcessorTime.TotalMilliseconds
        }
    }
    $process.WaitForExit()
    if ($overlap -or !(Test-ObservationWindow)) {
        Write-Output "Incomplete $attempt-$mode, build detected"
        continue
    }
    if ($process.ExitCode -ne 0) { throw 'Observer failed' }
    $pass++
    $result = [pscustomobject]@{
        attempt=$attempt
        mode=$mode
        elapsedMs=$timer.ElapsedMilliseconds
        sampledCpuMs=$cpu
        peakSampledRssBytes=$rss
        peakSampledHandles=$handles
        outputBytes=(Get-Item -LiteralPath "$base.json").Length
        trace=(Get-Content -LiteralPath "$base.log" -Raw)
    }
    $result | ConvertTo-Json -Compress | Add-Content -LiteralPath (Join-Path $dir 'cost.jsonl')
    $result | Format-List
}
if ($pass -ne $modes.Length) { throw 'Incomplete observation set' }
