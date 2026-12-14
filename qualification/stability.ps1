# Offline lab process only. Reject overlapping work and partial measurements.
$ErrorActionPreference = 'Stop'
$guard = Join-Path $env:LOCALAPPDATA 'AeroStorageWatch\ReserveGuard.ps1'
& powershell.exe -NoProfile -File $guard -EstimatedCBytes 16777216 -EstimatedDBytes 0 | Out-Host
if ($LASTEXITCODE -ne 0) { throw 'Storage admission failed' }
function Test-QuietLabWindow {
  $busy = Get-Process -Name cargo,rustc,cl,link,msbuild,ninja,cmake,cc1,benchmark,astral-forge,sentinel-check,ffmpeg,esbuild,HWiNFO64,HwMonitor64,MythCool,hardware-watch,PresentMon,astral-etw,astral-gpu,astral-windows -ErrorAction SilentlyContinue
  $other = Get-CimInstance Win32_Process -Filter "Name='node.exe' or Name='python.exe' or Name='dotnet.exe'" | Where-Object { $_.CommandLine -match '(?i)(\bbuild\b|benchmark|probe[/\\](lab|cost)|\bwebpack\b|esbuild|\btsc\b)' }
  return !($busy -or $other)
}

if (!(Test-QuietLabWindow)) { throw 'Busy window. No trial.' }
$info = New-Object System.Diagnostics.ProcessStartInfo
$info.FileName = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot 'target\debug\lab.exe')).Path
$info.Arguments = 'stability'
$info.UseShellExecute = $false
$info.CreateNoWindow = $true
$info.RedirectStandardOutput = $true
$worker = [System.Diagnostics.Process]::Start($info)
try {
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $read = $worker.StandardOutput.ReadToEndAsync()
    $overlap = $false
    while (!$worker.WaitForExit(150)) {
        if ($clock.Elapsed.TotalSeconds -ge 30) { throw 'Incomplete. Deadline exceeded.' }
        if (!(Test-QuietLabWindow)) { $overlap = $true }
    }
    if ($overlap -or !(Test-QuietLabWindow) -or $worker.ExitCode -ne 0) { throw 'Incomplete trial or build overlap.' }
    $read.GetAwaiter().GetResult()
} finally {
    $worker.Dispose()
}
