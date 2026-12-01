$ErrorActionPreference = 'Stop'
$scriptPath = Join-Path $PSScriptRoot '../crates/nostr-vpn-cli/src/windows_private_network_profile.ps1'
if (!(Test-Path $scriptPath)) { throw 'Missing automatic Windows tunnel profile configuration' }

# Exercise the production script without changing this machine's network profiles.
function Get-NetAdapter {
    param([switch]$IncludeHidden)
    if (!$IncludeHidden) { throw 'Hidden tunnel adapters must be included' }
    [pscustomobject]@{ Name = $state.adapterName; ifIndex = 42 }
    [pscustomobject]@{ Name = 'Wi-Fi'; ifIndex = 7 }
}
function Get-NetConnectionProfile {
    param($InterfaceIndex, $ErrorAction)
    if ($InterfaceIndex -ne 42) { throw 'Queried another network profile' }
    $state.queries++
    if ($state.queries -gt $state.missingQueries) {
        [pscustomobject]@{ InterfaceIndex = 42; NetworkCategory = $state.category }
    }
}
function Set-NetConnectionProfile {
    param($InterfaceIndex, $NetworkCategory, $ErrorAction)
    if ($InterfaceIndex -ne 42 -or $NetworkCategory -ne 'Private') { throw 'Changed an unintended profile' }
    if ($state.denyChange) { throw 'Policy denies profile changes' }
    $state.changes++
    $state.category = 'Private'
}
function Start-Sleep { param($Milliseconds) $state.sleeps++ }
function Reset-Case {
    $script:state = @{
        adapterName = 'nvpn'; category = 'Public'; queries = 0
        missingQueries = 0; changes = 0; sleeps = 0; denyChange = $false
    }
}
function Assert-Equal($expected, $actual, $message) {
    if ($expected -ne $actual) { throw "$message (expected $expected, got $actual)" }
}
function Invoke-Profile { & $scriptPath -InterfaceIndex 42 -InterfaceAlias 'nvpn' }

Reset-Case
Invoke-Profile
Assert-Equal 1 $state.changes 'Public profile must become Private'

Reset-Case
$state.category = 'Private'
Invoke-Profile
Assert-Equal 0 $state.changes 'An existing Private profile must not be rewritten'

Reset-Case
$state.category = 'DomainAuthenticated'
Invoke-Profile
Assert-Equal 0 $state.changes 'Domain policy must not be overridden'

Reset-Case
$state.missingQueries = 3
Invoke-Profile
Assert-Equal 1 $state.changes 'A late network profile must become Private'
Assert-Equal 3 $state.sleeps 'Wait only while the profile is unavailable'

Reset-Case
$state.missingQueries = 100
$failed = $false
try { Invoke-Profile } catch { $failed = $true }
Assert-Equal $true $failed 'Missing profiles must report failure'
Assert-Equal 10 $state.queries 'Missing-profile retries must be bounded'
Assert-Equal 9 $state.sleeps 'Do not sleep after the last attempt'

Reset-Case
$state.adapterName = 'Ethernet'
$failed = $false
try { Invoke-Profile } catch { $failed = $true }
Assert-Equal $true $failed 'An interface index reused by another adapter must be rejected'
Assert-Equal 0 $state.changes 'Never change another adapter profile'

Reset-Case
$state.denyChange = $true
$failed = $false
try { Invoke-Profile } catch { $failed = $true }
Assert-Equal $true $failed 'Policy failures must remain visible'
Assert-Equal 0 $state.sleeps 'Do not retry policy failures'

Write-Output 'WINDOWS_PRIVATE_NETWORK_PROFILE_CONTRACTS_OK (7 cases; no network changes)'
