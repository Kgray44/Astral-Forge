# Offline lab process only. Reject overlapping work and partial measurements.
function Get-LabExclusions {
  # Load the same inventory as First Light once, before any measured work.
  $source = Join-Path $PSScriptRoot '..\probe\sensor_owners.py'
  $names = @(& python.exe -I -B -S -c "import runpy,sys;print(*sorted(runpy.run_path(sys.argv[1])['SENSOR_TOOLS']))" $source)
  if ($LASTEXITCODE -ne 0 -or $names.Count -ne 1) { throw 'Sensor exclusions unavailable.' }
  $engines = $names[0].Split(' ')
  if (!$engines.Count -or ($engines -notmatch '^[a-z0-9_-]+\.exe$')) { throw 'Invalid sensor exclusions.' }
  foreach ($name in $engines) { [IO.Path]::GetFileNameWithoutExtension($name) }
  'cargo','rustc','cl','link','msbuild','ninja','cmake','cc1','benchmark','astral-forge','sentinel-check','ffmpeg','esbuild','PresentMon','astral-etw','astral-gpu','astral-windows'
}
function Test-QuietLabWindow([string[]]$Excluded) {
  $busy = Get-Process -ErrorAction Stop | Where-Object { $Excluded -contains $_.ProcessName }
  $other = Get-CimInstance Win32_Process -OperationTimeoutSec 2 -ErrorAction Stop -Filter "Name='node.exe' or Name='python.exe' or Name='dotnet.exe'" | Where-Object { $_.CommandLine -match '(?i)(\bbuild\b|benchmark|probe[/\\](lab|cost)|\bwebpack\b|esbuild|\btsc\b)' }
  return !($busy -or $other)
}

function Wait-QualificationLabWorker($Worker, [string[]]$Excluded) {
  try {
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $read = $Worker.StandardOutput.ReadToEndAsync()
    do {
      $finished = $Worker.WaitForExit(150)
      if (!(Test-QuietLabWindow $Excluded)) { throw 'Incomplete. Competing activity.' }
      if ($clock.Elapsed.TotalSeconds -ge 30) { throw 'Incomplete. Deadline exceeded.' }
    } until ($finished)
    if ($Worker.ExitCode -ne 0) { throw 'Incomplete. Worker failed.' }
    if (!$read.Wait(2000)) { throw 'Incomplete. Output not closed.' }
    $report = $read.GetAwaiter().GetResult()
    $data = ConvertFrom-Json -InputObject $report -ErrorAction Stop
    if ($data.subject -ne 'synthetic lab only' -or $data.runs.Count -ne 15) { throw 'Incomplete. Missing trials.' }
    foreach ($pass in 1..3) {
      foreach ($mode in 'passive','standard','engineering','benchmark','diagnostic') {
        $match = @($data.runs | Where-Object { $_.repeat -eq $pass -and $_.mode -eq $mode })
        if ($match.Count -ne 1) { throw 'Incomplete. Unpaired trials.' }
      }
    }
    $report
  } finally {
    try {
      # This fixed synthetic child owns the qualification lease. Never look it up by name.
      if (!$Worker.HasExited) {
        try { $Worker.Kill() } catch [System.InvalidOperationException] {
          if (!$Worker.HasExited) { throw }
        }
        if (!$Worker.WaitForExit(3000)) { throw 'Incomplete. Worker cleanup unconfirmed.' }
      }
    } finally { $Worker.Dispose() }
  }
}

# Dot sourcing exposes only the helper functions for hardware-free supervisor tests.
if ($MyInvocation.InvocationName -eq '.') { return }
$ErrorActionPreference = 'Stop'
$guard = Join-Path $env:LOCALAPPDATA 'AeroStorageWatch\ReserveGuard.ps1'
& powershell.exe -NoProfile -File $guard -EstimatedCBytes 16777216 -EstimatedDBytes 0 | Out-Host
if ($LASTEXITCODE -ne 0) { throw 'Storage admission failed' }
$exclusions = @(Get-LabExclusions)
if (!(Test-QuietLabWindow $exclusions)) { throw 'Busy window. No trial.' }
$info = New-Object System.Diagnostics.ProcessStartInfo
$info.FileName = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot 'target\debug\lab.exe')).Path
$info.Arguments = 'stability'
$info.UseShellExecute = $false
$info.CreateNoWindow = $true
$info.RedirectStandardOutput = $true
Wait-QualificationLabWorker ([System.Diagnostics.Process]::Start($info)) $exclusions
