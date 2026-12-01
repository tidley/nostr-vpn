param(
    [Parameter(Mandatory = $true)][uint32]$InterfaceIndex,
    [Parameter(Mandatory = $true)][string]$InterfaceAlias
)
$ErrorActionPreference = 'Stop'

# NLA can publish the profile after Wintun creation. Never change the default
# profile for unidentified networks: only this owned tunnel is trusted.
for ($attempt = 0; $attempt -lt 10; $attempt++) {
    $adapter = Get-NetAdapter -IncludeHidden -ErrorAction Stop |
        Where-Object { $_.ifIndex -eq $InterfaceIndex }
    if ($adapter.Name -cne $InterfaceAlias) {
        throw 'Tunnel interface identity changed before network profile configuration'
    }
    $profiles = @(Get-NetConnectionProfile -InterfaceIndex $InterfaceIndex -ErrorAction SilentlyContinue)
    if ($profiles.Count -gt 0) {
        # Domain policy is authoritative; Private is already the desired state.
        if (@($profiles | Where-Object { $_.NetworkCategory -eq 'DomainAuthenticated' }).Count -gt 0) {
            return
        }
        if (@($profiles | Where-Object { $_.NetworkCategory -eq 'Public' }).Count -gt 0) {
            Set-NetConnectionProfile -InterfaceIndex $InterfaceIndex -NetworkCategory Private -ErrorAction Stop
        }
        return
    }
    if ($attempt -lt 9) { Start-Sleep -Milliseconds 500 }
}
throw "Windows did not publish a network profile for tunnel interface $InterfaceIndex"
