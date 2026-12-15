#requires -Version 5.1
#requires -RunAsAdministrator
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidateSet('Install','Update','Remove')][string]$Action,
    [Parameter(Mandatory)][ValidatePattern('^S-1-5-21-[0-9-]+$')][string]$Owner,
    [Parameter(Mandatory)][ValidatePattern('^[A-Fa-f0-9]{64}$')][string]$Sha256
)
$ErrorActionPreference='Stop'
$identity=[Security.Principal.WindowsIdentity]::GetCurrent()
if (-not [Environment]::Is64BitProcess -or $identity.User.Value -cne $Owner) {throw 'Use the same Windows account and 64-bit Windows PowerShell.'}
$floor=32212254720L
if ([IO.DriveInfo]::new('C').AvailableFreeSpace -le $floor+67108864L -or [IO.DriveInfo]::new('D').AvailableFreeSpace -le $floor) {throw 'Storage reserve held'}
$name='AstralForgeDiagnostics'
$base='C:\Program Files'
$folder=Join-Path $base 'Astral Forge Diagnostics'
$binary=Join-Path $folder 'astral-etw.exe'
$path='"'+$binary+'" --diagnostics-service '+$Owner
$sc=Join-Path ([Environment]::SystemDirectory) 'sc.exe'
$sec=[Security.AccessControl.DirectorySecurity]::new()
$sec.SetSecurityDescriptorSddlForm("O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;$Owner)")
function Assert-LocalObject([string]$PathName) {
    $entry=Get-Item -Force -LiteralPath $PathName
    if ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint) {throw 'Reparse point refused'}
}
function Assert-ProtectedObject([string]$PathName) {
    Assert-LocalObject $PathName
    $acl=Get-Acl -LiteralPath $PathName
    $privileged=@('S-1-5-18','S-1-5-32-544')
    if ($acl.GetOwner([Security.Principal.SecurityIdentifier]).Value -notin $privileged) {throw 'Object is not administrator owned'}
    foreach ($ace in $acl.GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier])) {
        if ($ace.IdentityReference.Value -notin $privileged -and
            ($ace.IdentityReference.Value -ne $Owner -or ([long]$ace.FileSystemRights -band (-bnot 0x1200a9)))) {
            throw 'Unexpected file permissions'
        }
    }
}
function Get-DiagnosticService {
    Get-CimInstance Win32_Service -Filter "Name='AstralForgeDiagnostics'" -ErrorAction Stop
}
function Assert-Registration {
    $s=Get-DiagnosticService
    if (-not $s -or $s.PathName -cne $path -or $s.StartName -ne 'LocalSystem' -or $s.StartMode -ne 'Manual' -or $s.State -ne 'Stopped') {throw 'Expected an idle, enrolled service for this account'}
    $key=Get-ItemProperty -LiteralPath "HKLM:\SYSTEM\CurrentControlSet\Services\$name"
    if ($key.Type -ne 16 -or ($key.RequiredPrivileges -join '/') -cne 'SeChangeNotifyPrivilege/SeSystemProfilePrivilege') {throw 'Unexpected service privilege configuration'}
    $sd=& $sc sdshow $name
    if ($LASTEXITCODE -ne 0) {throw 'Unable to read back service security'}
    $descriptor=[Security.AccessControl.RawSecurityDescriptor]::new(($sd -join '').Trim())
    $rules=@($descriptor.DiscretionaryAcl)
    $matching=@($rules | Where-Object {$_.SecurityIdentifier.Value -eq $Owner -and $_.AccessMask -eq 20 -and $_.AceType -eq 'AccessAllowed'})
    if ($rules.Count -ne 3 -or $matching.Count -ne 1 -or
        @($rules | Where-Object {$_.SecurityIdentifier.Value -notin @('S-1-5-18','S-1-5-32-544',$Owner)}).Count) {throw 'Start/query permission not confirmed'}
}
function Copy-VerifiedBinary([string]$To) {
    $from=Join-Path $PSScriptRoot 'target\release\astral-etw.exe'
    Assert-LocalObject $from
    $inputStream=[IO.File]::Open($from,'Open','Read','Read')
    try {
        if ($inputStream.Length -lt 1 -or $inputStream.Length -gt 16MB) {throw 'Unexpected package size'}
        $fs=[Security.AccessControl.FileSecurity]::new()
        $fs.SetSecurityDescriptorSddlForm("O:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;0x1200a9;;;$Owner)")
        $outputStream=[IO.FileStream]::new($To,[IO.FileMode]::CreateNew,[Security.AccessControl.FileSystemRights]::Write,[IO.FileShare]::None,4096,[IO.FileOptions]::None,$fs)
        try {$inputStream.CopyTo($outputStream)} finally {$outputStream.Dispose()}
    } finally {$inputStream.Dispose()}
    Assert-ProtectedObject $To
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $To).Hash -ne $Sha256) {throw 'Installed file hash mismatch'}
}
if ([Environment]::GetFolderPath('ProgramFiles') -cne $base) {throw 'This installation requires the local system Program Files path'}
Assert-LocalObject $base
$s=Get-DiagnosticService
if ($Action -ne 'Install') {
    Assert-Registration
    Assert-ProtectedObject $folder
    Assert-ProtectedObject $binary
    if (@(Get-ChildItem -LiteralPath $folder -Force).Count -ne 1) {throw 'Unexpected contents, refusing changes'}
}
switch ($Action) {
    'Install' {
        if ($s -or (Test-Path -LiteralPath $folder) -or (Test-Path -LiteralPath "HKLM:\SYSTEM\CurrentControlSet\Services\$name")) {throw 'Existing service or folder. No changes made.'}
        $owned=$false
        $registered=$false
        try {
            [IO.Directory]::CreateDirectory($folder,$sec) | Out-Null
            Assert-ProtectedObject $folder
            $owned=$true
            Copy-VerifiedBinary $binary
            $resource=New-Service -Name $name -DisplayName 'Astral Forge Diagnostics' -BinaryPathName $path -StartupType Manual -Description 'Runs one bounded local Astral Forge event count on demand and exits.'
            $registered=$true
            $resource.Dispose()
            & $sc privs $name 'SeChangeNotifyPrivilege/SeSystemProfilePrivilege'
            if ($LASTEXITCODE -ne 0) {throw 'Could not restrict service privileges'}
            & $sc sdset $name "D:P(A;;0xf01ff;;;SY)(A;;0xf01ff;;;BA)(A;;LCRP;;;$Owner)"
            if ($LASTEXITCODE -ne 0) {throw 'Service ACL setup failed'}
            Assert-Registration
        } catch {
            if ($registered) {
                & $sc delete $name
                if ($LASTEXITCODE -ne 0 -or (Get-DiagnosticService)) {throw 'Service rollback incomplete. Check registration before further use.'}
            }
            if ($owned) {
                if ([IO.File]::Exists($binary)) {[IO.File]::Delete($binary)}
                [IO.Directory]::Delete($folder,$false)
            }
            throw
        }
    }
    'Update' {
        $pending=Join-Path $folder 'pending.exe'
        $backup=Join-Path $folder 'previous.exe'
        try {
            Copy-VerifiedBinary $pending
            Assert-Registration
            [IO.File]::Replace($pending,$binary,$backup)
            try {
                Assert-ProtectedObject $binary
                Assert-Registration
                if ((Get-FileHash -LiteralPath $binary).Hash -ne $Sha256) {throw 'Update digest mismatch'}
            } catch {
                [IO.File]::Replace($backup,$binary,$null)
                throw
            }
            [IO.File]::Delete($backup)
        } finally {
            if ([IO.File]::Exists($pending)) {[IO.File]::Delete($pending)}
        }
    }
    'Remove' {
        if ((Get-FileHash -LiteralPath $binary).Hash -ne $Sha256) {throw 'Removal digest mismatch'}
        & $sc delete $name
        if ($LASTEXITCODE -ne 0 -or (Get-DiagnosticService)) {throw 'Removal pending. Files preserved.'}
        [IO.File]::Delete($binary)
        [IO.Directory]::Delete($folder,$false)
    }
}
[pscustomobject]@{action=$Action;installed=[bool](Get-DiagnosticService);file=[IO.File]::Exists($binary);approvedHash=$Sha256} | ConvertTo-Json -Compress
