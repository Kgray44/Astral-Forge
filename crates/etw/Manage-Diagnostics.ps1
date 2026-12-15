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
    if (-not $acl.AreAccessRulesProtected -or $acl.GetOwner([Security.Principal.SecurityIdentifier]).Value -ne 'S-1-5-32-544') {throw 'Object owner or DACL not protected'}
    $expected=@{'S-1-5-18'=0x1f01ff;'S-1-5-32-544'=0x1f01ff;$Owner=0x1200a9}
    $inherit=if ($PathName -eq $folder) {3} else {0}
    foreach ($ace in $acl.GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier])) {
        $id=$ace.IdentityReference.Value
        if (-not $expected.ContainsKey($id) -or [int]$ace.FileSystemRights -ne $expected[$id] -or
            $ace.AccessControlType -ne 'Allow' -or $ace.IsInherited -or [int]$ace.InheritanceFlags -ne $inherit -or
            [int]$ace.PropagationFlags -ne 0) {throw 'Unexpected file permissions'}
        $expected.Remove($id)
    }
    if ($expected.Count -ne 0) {throw 'Incomplete object ACL'}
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
    if (-not ($descriptor.ControlFlags -band [Security.AccessControl.ControlFlags]::DiscretionaryAclProtected)) {throw 'Unprotected service DACL'}
    $expected=@{'S-1-5-18'=0xf01ff;'S-1-5-32-544'=0xf01ff;$Owner=20}
    foreach ($rule in $descriptor.DiscretionaryAcl) {
        $id=$rule.SecurityIdentifier.Value
        if (-not $expected.ContainsKey($id) -or $rule.AccessMask -ne $expected[$id] -or
            $rule.AceType -ne 'AccessAllowed' -or [int]$rule.AceFlags -ne 0) {throw 'Unexpected service principal or access'}
        $expected.Remove($id)
    }
    if ($expected.Count -ne 0) {throw 'Incomplete service ACL'}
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
            $owned=$true
            Assert-ProtectedObject $folder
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
            $reason=$_
            try {
                $existing=Get-DiagnosticService
                if ($existing) {
                    if (-not $registered -or $existing.PathName -cne $path -or $existing.State -ne 'Stopped') {
                        throw 'Unexpected or active registration'
                    }
                    & $sc delete $name
                    if ($LASTEXITCODE -ne 0) {throw 'Registration rollback failed'}
                }
                if ((Get-DiagnosticService) -or (Test-Path -LiteralPath "HKLM:\SYSTEM\CurrentControlSet\Services\$name")) {
                    throw 'Registration rollback is pending'
                }
                if ($owned) {
                    Assert-LocalObject $folder
                    if ([IO.File]::Exists($binary)) {
                        Assert-LocalObject $binary
                        [IO.File]::Delete($binary)
                    }
                    [IO.Directory]::Delete($folder,$false)
                    if (Test-Path -LiteralPath $folder) {throw 'Directory cleanup failed'}
                }
            } catch {throw "RECOVERY REQUIRED. Preserve remaining files and inspect the registration. $_"}
            throw "Install rolled back. $reason"
        }
    }
    'Update' {
        $pending=Join-Path $folder 'pending.exe'
        $backup=Join-Path $folder 'previous.exe'
        $prior=(Get-FileHash -LiteralPath $binary).Hash
        $replaced=$false
        try {
            Copy-VerifiedBinary $pending
            Assert-Registration
            [IO.File]::Replace($pending,$binary,$backup)
            $replaced=$true
            Assert-ProtectedObject $binary
            Assert-Registration
            if ((Get-FileHash -LiteralPath $binary).Hash -ne $Sha256) {throw 'Update digest mismatch'}
            [IO.File]::Delete($backup)
        } catch {
            $reason=$_
            try {
                Assert-Registration
                if ($replaced) {
                    Assert-ProtectedObject $backup
                    if ((Get-FileHash -LiteralPath $backup).Hash -ne $prior) {throw 'Previous file changed'}
                    [IO.File]::Replace($backup,$binary,$pending)
                }
                Assert-ProtectedObject $binary
                if ((Get-FileHash -LiteralPath $binary).Hash -ne $prior -or [IO.File]::Exists($backup)) {throw 'Prior image unconfirmed'}
                Assert-Registration
                if ([IO.File]::Exists($pending)) {Assert-LocalObject $pending; [IO.File]::Delete($pending)}
            } catch {throw "RECOVERY REQUIRED. Preserve the package and inspect the registration. $_"}
            throw "Update rolled back. $reason"
        }
    }
    'Remove' {
        if ((Get-FileHash -LiteralPath $binary).Hash -ne $Sha256) {throw 'Removal digest mismatch'}
        & $sc delete $name
        if ($LASTEXITCODE -ne 0 -or (Get-DiagnosticService) -or (Test-Path -LiteralPath "HKLM:\SYSTEM\CurrentControlSet\Services\$name")) {throw 'RECOVERY REQUIRED. Removal pending. Files preserved.'}
        [IO.File]::Delete($binary)
        [IO.Directory]::Delete($folder,$false)
    }
}
[pscustomobject]@{action=$Action;installed=[bool](Get-DiagnosticService);file=[IO.File]::Exists($binary);approvedHash=$Sha256} | ConvertTo-Json -Compress
