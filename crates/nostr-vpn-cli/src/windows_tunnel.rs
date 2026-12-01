use anyhow::{Context, Result, anyhow};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WindowsInterfaceAddress {
    pub address: Ipv4Addr,
    pub mask: Ipv4Addr,
}

pub(crate) fn windows_interface_address(address: &str) -> Result<WindowsInterfaceAddress> {
    let (ip, prefix_len) = address
        .trim()
        .split_once('/')
        .ok_or_else(|| anyhow!("windows interface address must be IPv4 CIDR"))?;
    let address = ip
        .parse::<Ipv4Addr>()
        .with_context(|| format!("invalid IPv4 interface address {ip}"))?;
    let prefix_len = prefix_len
        .parse::<u8>()
        .with_context(|| format!("invalid IPv4 prefix length {prefix_len}"))?;
    if prefix_len > 32 {
        return Err(anyhow!("invalid IPv4 prefix length {prefix_len}"));
    }

    Ok(WindowsInterfaceAddress {
        address,
        mask: ipv4_netmask(prefix_len),
    })
}

fn ipv4_netmask(prefix_len: u8) -> Ipv4Addr {
    if prefix_len == 0 {
        return Ipv4Addr::UNSPECIFIED;
    }

    Ipv4Addr::from(u32::MAX << (32 - prefix_len))
}

#[cfg(any(target_os = "windows", test))]
fn windows_private_network_profile_script(interface_index: u32, interface_alias: &str) -> String {
    use base64::Engine;

    let script = include_str!("windows_private_network_profile.ps1");
    // PowerShell also treats smart apostrophes as quote delimiters. Keep the
    // adapter alias out of executable source rather than escaping delimiters.
    let alias = base64::engine::general_purpose::STANDARD.encode(interface_alias.as_bytes());
    format!(
        "& {{\n{script}\n}} -InterfaceIndex {interface_index} -InterfaceAlias ([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{alias}')))"
    )
}

#[cfg(target_os = "windows")]
pub(crate) fn set_private_network_profile(
    interface_index: u32,
    interface_alias: &str,
) -> Result<()> {
    let script = windows_private_network_profile_script(interface_index, interface_alias);
    let output = crate::wg_upstream_runtime::run_windows_command_with_timeout(
        std::process::Command::new("powershell").args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &script,
        ]),
        "Windows tunnel network profile configuration",
        std::time::Duration::from_secs(15),
    )?;
    if !output.status.success() {
        return Err(anyhow!(
            "could not set tunnel interface {interface_index} to Private: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

#[cfg(any(target_os = "windows", test))]
use std::net::Ipv4Addr;
#[cfg(target_os = "windows")]
use std::sync::Arc;
#[cfg(target_os = "windows")]
use wintun::Session;

#[cfg(target_os = "windows")]
pub(crate) fn write_tunnel_packet_slices<'a, I>(session: &Arc<Session>, packets: I) -> Result<()>
where
    I: IntoIterator<Item = &'a [u8]>,
{
    for packet in packets {
        let size = u16::try_from(packet.len())
            .map_err(|_| anyhow!("tunnel packet too large for wintun: {}", packet.len()))?;
        let mut outbound = session
            .allocate_send_packet(size)
            .context("failed to allocate packet for wintun session")?;
        outbound.bytes_mut().copy_from_slice(packet);
        session.send_packet(outbound);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use super::{WindowsInterfaceAddress, windows_interface_address};

    #[test]
    fn private_network_profile_command_quotes_the_exact_tunnel_identity() {
        use base64::Engine;

        let script = super::windows_private_network_profile_script(42, "nvpn's tunnel");
        let alias = base64::engine::general_purpose::STANDARD.encode("nvpn's tunnel");
        assert!(script.ends_with(&format!(
            "-InterfaceIndex 42 -InterfaceAlias ([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{alias}')))"
        )));
        assert!(script.contains("Set-NetConnectionProfile -InterfaceIndex $InterfaceIndex"));
        assert!(!script.contains("Set-NetConnectionProfile -Name"));
    }

    #[test]
    fn private_network_profile_alias_is_data_not_powershell_source() {
        for alias in ["nvpn’s tunnel", "nvpn‘; throw 'injected'; #", "nvpn\n`$()"] {
            let script = super::windows_private_network_profile_script(42, alias);
            assert!(
                !script.contains(alias),
                "alias must not become executable source"
            );
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn private_network_profile_script_contracts() {
        let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/test-windows-private-network-profile.ps1");
        let output = crate::wg_upstream_runtime::run_windows_command_with_timeout(
            std::process::Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-File"])
                .arg(script),
            "Windows private network profile contracts",
            std::time::Duration::from_secs(20),
        )
        .expect("run profile contracts without changing host profiles");
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn parses_windows_interface_address_from_cidr() {
        assert_eq!(
            windows_interface_address("10.44.0.7/24").expect("parsed address"),
            WindowsInterfaceAddress {
                address: Ipv4Addr::new(10, 44, 0, 7),
                mask: Ipv4Addr::new(255, 255, 255, 0),
            }
        );
        assert_eq!(
            windows_interface_address("10.44.0.7/32").expect("parsed address"),
            WindowsInterfaceAddress {
                address: Ipv4Addr::new(10, 44, 0, 7),
                mask: Ipv4Addr::new(255, 255, 255, 255),
            }
        );
    }

    #[test]
    fn rejects_non_ipv4_windows_interface_address() {
        assert!(windows_interface_address("fd00::7/64").is_err());
        assert!(windows_interface_address("10.44.0.7").is_err());
    }
}
