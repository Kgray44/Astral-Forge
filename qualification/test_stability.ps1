# Private PowerShell process only. No real inventory, benchmark or child termination.
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'stability.ps1')
$exclusions = @(Get-LabExclusions)
function Get-Process {
  [CmdletBinding()] param()
  if ($script:image -eq 'error') { throw 'Inventory unavailable' }
  [pscustomobject]@{ ProcessName = $script:image }
}
function Get-CimInstance { }
foreach ($image in 'HWiNFO','HWiNFO32','HWiNFO64','HWMonitor','HWMonitor64','MythCool','hardware-watch','cargo') {
  if (Test-QuietLabWindow $exclusions) { throw "Missed conflict $image" }
}
$rows = foreach ($pass in 1..3) {
  foreach ($mode in 'passive','standard','engineering','benchmark','diagnostic') {
    @{ repeat = $pass; mode = $mode }
  }
}
function Test-LabOutcome([string]$ImageName, [bool]$Finished, [string]$Reason, $Runs) {
  $script:image = $ImageName
  $json = ConvertTo-Json -Compress -Depth 4 -InputObject @{ subject = 'synthetic lab only'; runs = $Runs }
  $stub = [pscustomobject]@{
    StandardOutput = [IO.StringReader]::new($json)
    HasExited = $Finished
    ExitCode = 0
    Stopped = $false
    Reaped = $false
    Disposed = $false
  }
  $stub | Add-Member ScriptMethod WaitForExit {
    param($Millis)
    if ($this.Stopped -and $Millis -eq 3000) { $this.Reaped = $true }
    return $this.HasExited
  }
  $stub | Add-Member ScriptMethod Kill { $this.Stopped = $true; $this.HasExited = $true }
  $stub | Add-Member ScriptMethod Dispose { $this.Disposed = $true }
  $result = $null
  $failure = ''
  try { $result = Wait-QualificationLabWorker $stub $exclusions }
  catch { $failure = $_.Exception.Message }
  if (!$stub.Disposed -or $stub.Stopped -eq $Finished -or $stub.Reaped -eq $Finished) {
    throw "Incorrect cleanup on $ImageName"
  }
  if ($Reason) {
    if ($result -or !$failure.Contains($Reason)) { throw "Unexpected outcome on $ImageName ($failure)" }
  } elseif ($failure -or $result -ne $json) { throw "Missing clean report ($failure)" }
}
Test-LabOutcome 'quiet' $true '' $rows
Test-LabOutcome 'HWiNFO32' $false 'Competing activity' $rows
Test-LabOutcome 'HWMonitor' $true 'Competing activity' $rows
Test-LabOutcome 'error' $false 'Inventory unavailable' $rows
Test-LabOutcome 'quiet' $true 'Missing trials' $rows[0..13]
Test-LabOutcome 'quiet' $true 'Unpaired trials' ($rows[0..13] + $rows[0])
