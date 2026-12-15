# Test the installer on a disposable GitHub-hosted Windows VM. Never start
# the service or request a logger. The AERO disk readings alone are mocked.
#requires -Version 5.1
#requires -RunAsAdministrator
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:AF_RUNNER_TYPE -ne 'github-hosted' -or
    -not $env:ImageOS -or (Test-Path "$env:LOCALAPPDATA\AeroStorageWatch")) {throw 'Disposable hosted Windows only'}
if ([IO.DriveInfo]::new('C').AvailableFreeSpace -lt 128MB) {throw 'No fixture budget'}
$root='C:\Program Files\Astral Forge Diagnostics'
$worker=Join-Path $root 'astral-etw.exe'
$key='HKLM:\SYSTEM\CurrentControlSet\Services\AstralForgeDiagnostics'
$source=Join-Path $PSScriptRoot 'Manage-Diagnostics.ps1'
$test=Join-Path $PSScriptRoot 'installer-fixture.ps1'
$binary=Join-Path $PSScriptRoot 'target\release\astral-etw.exe'
$user=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$sha=(Get-FileHash -LiteralPath $binary).Hash
$body=[IO.File]::ReadAllText($source)
$live=[regex]::Matches($body,'\[IO\.DriveInfo\]::new\(''[CD]''\)\.AvailableFreeSpace')
if ($live.Count -ne 2 -or (Test-Path $root) -or (Test-Path $key) -or (Test-Path $test)) {throw 'Unexpected fixture state'}
foreach ($expression in $live) {$body=$body.Replace($expression.Value,'(64GB)')}
function Invoke-Case([string]$Code,[string]$Action,[string]$Digest,[string]$Expected='') {
    try {
        [IO.File]::WriteAllText($test,$Code)
        & $test -Action $Action -Owner $user -Sha256 $Digest
    } catch {
        if (-not $Expected -or $_.Exception.Message -notlike "*$Expected*") {throw}
        Write-Output "Confirmed failure case $Expected"
        return
    }
    if ($Expected) {throw "Expected failure $Expected"}
}
function Assert-Clean {
    if ((Test-Path $key) -or (Test-Path $root)) {throw 'Fixture rollback incomplete'}
}
function Assert-Idle {
    if ((Get-Service -Name AstralForgeDiagnostics).Status -ne 'Stopped' -or (Get-FileHash -LiteralPath $worker).Hash -ne $sha) {throw 'Idle state mismatch'}
}
try {
    Invoke-Case ($body.Replace('$owned=$true','$owned=$true; throw "directory fixture"')) Install $sha 'Install rolled back. directory fixture'
    Assert-Clean
    Invoke-Case $body Install ('0'*64) 'Install rolled back. Installed file hash mismatch'
    Assert-Clean
    Invoke-Case ($body.Replace('$resource.Dispose()','$resource.Dispose(); throw "registration fixture"')) Install $sha 'Install rolled back. registration fixture'
    Assert-Clean
    Invoke-Case $body Install $sha
    Assert-Idle
    Invoke-Case $body Install $sha 'Existing service or folder'
    Invoke-Case $body Update ('0'*64) 'Update rolled back'
    Assert-Idle
    Invoke-Case ($body.Replace('$replaced=$true','$replaced=$true; throw "replacement fixture"')) Update $sha 'Update rolled back. replacement fixture'
    Assert-Idle
    Invoke-Case $body Update $sha
    Assert-Idle
    Invoke-Case $body Remove ('0'*64) 'Removal digest mismatch'
    Assert-Idle
    Invoke-Case $body Remove $sha
    Assert-Clean
    Write-Output 'Enrollment, denial, rollback, update and removal verified. No service start.'
} finally {
    [IO.File]::Delete($test)
}
