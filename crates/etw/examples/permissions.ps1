# Optional PowerShell 7 audit after a release build. No session is created.
$ErrorActionPreference = 'Stop'
if (-not $IsWindows) { throw 'Windows only' }
$exe = Join-Path $PSScriptRoot '..\target\release\astral-etw.exe'
$profiles = @('MemoryInfo', 'Memory', 'Lifecycle', 'Disk', 'File', 'Network',
              'Scheduling', 'Interrupts', 'Faults', 'FrameContext', 'DiskRequests')
$controls = [ordered]@{ Default = '0811c1af7a074a0682ed869455cdf713' }
foreach ($profile in $profiles) {
    $json = & $exe permissions $profile
    if ($LASTEXITCODE -ne 0) { throw "Permission inventory failed for $profile" }
    $report = $json | ConvertFrom-Json -AsHashtable
    if ($report.profile -cne $profile -or $report.provider_enable.Count -eq 0) {
        throw "Missing control GUID for $profile"
    }
    foreach ($id in $report.provider_enable.Keys) { $controls[$id] = $id }
    $json
}
if ($controls.Count -ne 7) { throw 'Unexpected control set' }

# Inspect only selected built-in role masks. This cannot calculate effective
# membership, deny ordering, conditional ACEs or system privilege requirements.
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class TraceInventory {
    [DllImport("advapi32.dll", ExactSpelling=true)]
    public static extern uint EventAccessQuery(ref Guid id, [Out] byte[] data, ref uint size);
}
"@
$roles = @{
    'S-1-5-32-559' = 'PerformanceLogUsers'
    'S-1-5-32-544' = 'Administrators'
    'S-1-5-32-545' = 'Users'
    'S-1-5-11' = 'AuthenticatedUsers'
    'S-1-1-0' = 'Everyone'
}
foreach ($entry in $controls.GetEnumerator()) {
    $guid = [guid]$entry.Value
    $buffer = [byte[]]::new(65536)
    $size = [uint32]$buffer.Length
    $code = [TraceInventory]::EventAccessQuery([ref]$guid, $buffer, [ref]$size)
    $result = [ordered]@{ control = $entry.Key; query = $code; role_entries = @() }
    if ($code -eq 0) {
        $sd = [System.Security.AccessControl.RawSecurityDescriptor]::new($buffer, 0)
        $result['dacl_present'] = $null -ne $sd.DiscretionaryAcl
        foreach ($ace in $sd.DiscretionaryAcl) {
            if ($ace -isnot [System.Security.AccessControl.CommonAce] -or $ace.IsCallback) { continue }
            $role = $roles[$ace.SecurityIdentifier.Value]
            if ($role) {
                $result.role_entries += [ordered]@{
                    role = $role
                    type = $ace.AceQualifier.ToString()
                    mask = ('0x{0:X8}' -f $ace.AccessMask)
                    enable_bit = [bool]($ace.AccessMask -band 0x80)
                }
            }
        }
    }
    $result | ConvertTo-Json -Depth 4 -Compress
}
