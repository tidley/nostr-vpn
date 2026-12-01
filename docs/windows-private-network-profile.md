# Windows tunnel network profile

The Windows daemon sets its mesh tunnel's network profile to **Private** after
successful tunnel startup, including after tunnel recreation. Windows can assign
a new numbered profile even when the adapter alias stays the same.

The change is limited to the tunnel's interface index. The daemon checks that the
adapter still has the expected alias before changing the profile. It does not
change Wi-Fi, Ethernet, the separate WireGuard upstream adapter, or the default
policy for unidentified networks. Domain-authenticated profiles remain unchanged.

Private enables applicable Windows Private-profile firewall rules. This can
include file sharing; it does not itself enable a file server or grant file
permissions. Network members must therefore be trusted for the services allowed
by those firewall rules.

Windows network detection can lag behind adapter creation. Startup checks for
the profile at most ten times, 500 ms apart. The whole PowerShell operation has
a 15-second timeout. A failure produces a daemon log warning without stopping
the VPN. Group Policy can prevent the change.

## Regression checks

In the configured Windows development VM, run:

```powershell
powershell.exe -NoProfile -File scripts\test-windows-private-network-profile.ps1
cargo test -p nvpn windows_tunnel::tests
dotnet build windows\NostrVpn.Windows\NostrVpn.Windows.csproj -p:EnableWindowsTargeting=true
```

The script contract test replaces network cmdlets with controlled fixtures. It
does not change the host's network profiles and is not a live Windows network
test.

## Live reconnect check

Use the candidate daemon in the development VM, not a production machine.
Before testing, record the categories of the physical adapters. In an elevated
PowerShell window, inspect the mesh interface:

```powershell
$tunnelAlias = 'nvpn' # Use the alias configured for the test tunnel.
Get-NetConnectionProfile -InterfaceAlias $tunnelAlias |
    Select-Object InterfaceAlias, InterfaceIndex, Name, NetworkCategory
```

Start the VPN and wait for startup to finish. Its profile must be Private.
Reconnect twice and restart the test daemon once. Check the current profile
after each start; do not rely on a previous profile name or interface index.
Confirm that physical-adapter categories remain unchanged and peer traffic still
works. Check the daemon log for profile-configuration warnings. Do not manually
set the profile to Private during this test, since that would hide a failure.

This is not a change to profile numbering, DNS, routes, mesh membership or FIPS
wire formats. It does not monitor later administrative category changes on a
tunnel that remains running.
