# Embedded, fixed Windows PowerShell worker. No command, path or group from IPC.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$dir = Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'LibreHardwareMonitor'
$dll = Join-Path $dir 'LibreHardwareMonitorLib.dll'
if (-not (Test-Path -LiteralPath $dll -PathType Leaf)) { exit 2 }
$version = [Reflection.AssemblyName]::GetAssemblyName($dll).Version
if ($version.ToString(3) -ne '0.9.6') { exit 4 }
$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
if ([Security.Principal.WindowsPrincipal]::new($identity).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { exit 5 }
function Test-EngineConflict {
    $engines = 'HWiNFO*','HWMonitor*','LibreHardwareMonitor*','OpenHardwareMonitor*','AIDA64*','*RyzenMaster*','*AMDuProf*','FanControl*','*Afterburner*','CPUZ*','*CPU-Z*','GPU-Z*','smartctl*','DiskInfo*','MythCool*'
    return [bool](Get-Process | Where-Object {
        $name = $_.ProcessName
        foreach ($pattern in $engines) { if ($name -like $pattern) { return $true } }
        return $false
    } | Select-Object -First 1)
}
if (Test-EngineConflict) { exit 3 }
$nodes = [Collections.Generic.List[object]]::new()
function Read-HardwareNode($node, [string]$parent, [int]$depth) {
    if ($depth -gt 16 -or $nodes.Count -ge 1024) { throw 'tree size' }
    $node.Update()
    $id = $node.Identifier.ToString()
    $rows = foreach ($sensor in $node.Sensors) {
        @{id=$sensor.Identifier.ToString(); name=$sensor.Name; type=$sensor.SensorType.ToString(); value=$sensor.Value}
    }
    $nodes.Add(@{id=$id; parent=$parent; name=$node.Name; kind=$node.HardwareType.ToString(); sensors=@($rows)})
    foreach ($child in $node.SubHardware) { Read-HardwareNode $child $id ($depth+1) }
}
try {
    [void][Reflection.Assembly]::LoadFrom($dll)
    $computer = [LibreHardwareMonitor.Hardware.Computer]::new()
    $computer.IsCpuEnabled = $true
    $computer.IsBatteryEnabled = $true
    try {
        $computer.Open()
        # Allow delta-based sensors to establish a baseline after initialization.
        Start-Sleep -Milliseconds 1000
        if (Test-EngineConflict) { exit 3 }
        foreach ($node in $computer.Hardware) { Read-HardwareNode $node '' 0 }
    } finally { $computer.Close() }
    [Console]::Write((ConvertTo-Json -InputObject @{version=$version.ToString(); nodes=$nodes.ToArray()} -Depth 6 -Compress))
} catch [UnauthorizedAccessException] { exit 5 } catch { exit 1 }
