//! Tells public internet addresses from private, loopback, and reserved ones.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::LazyLock;

use regex::Regex;

const IPV4_NETWORKS: [(Ipv4Addr, u8); 16] = [
    (Ipv4Addr::new(0, 0, 0, 0), 8),
    (Ipv4Addr::new(10, 0, 0, 0), 8),
    (Ipv4Addr::new(100, 64, 0, 0), 10),
    (Ipv4Addr::new(127, 0, 0, 0), 8),
    (Ipv4Addr::new(169, 254, 0, 0), 16),
    (Ipv4Addr::new(172, 16, 0, 0), 12),
    (Ipv4Addr::new(192, 0, 0, 0), 24),
    (Ipv4Addr::new(192, 0, 2, 0), 24),
    (Ipv4Addr::new(192, 88, 99, 0), 24),
    (Ipv4Addr::new(192, 168, 0, 0), 16),
    (Ipv4Addr::new(198, 18, 0, 0), 15),
    (Ipv4Addr::new(198, 51, 100, 0), 24),
    (Ipv4Addr::new(203, 0, 113, 0), 24),
    (Ipv4Addr::new(224, 0, 0, 0), 4),
    (Ipv4Addr::new(240, 0, 0, 0), 4),
    (Ipv4Addr::new(255, 255, 255, 255), 32),
];

const IPV6_NETWORKS: [(Ipv6Addr, u8); 10] = [
    (Ipv6Addr::UNSPECIFIED, 128),
    (Ipv6Addr::LOCALHOST, 128),
    (Ipv6Addr::new(0xfc00, 0, 0, 0, 0, 0, 0, 0), 7),
    (Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 0), 10),
    (Ipv6Addr::new(0xfec0, 0, 0, 0, 0, 0, 0, 0), 10),
    (Ipv6Addr::new(0xff00, 0, 0, 0, 0, 0, 0, 0), 8),
    (Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 0), 32),
    (Ipv6Addr::new(0x100, 0, 0, 0, 0, 0, 0, 0), 64),
    // Teredo: the whole prefix, not the embedded IPv4 address.
    (Ipv6Addr::new(0x2001, 0, 0, 0, 0, 0, 0, 0), 32),
    (Ipv6Addr::new(0x64, 0xff9b, 1, 0, 0, 0, 0, 0), 48),
];

/// Classifies IP addresses, like `Embed\Http\IpClassifier`.
pub struct IpClassifier;

impl IpClassifier {
    /// Whether the address belongs to the public internet.
    ///
    /// IPv6 addresses that embed an IPv4 one (mapped, NAT64, 6to4, compatible) are judged by
    /// the IPv4 address inside them.
    pub fn is_public(ip: &str) -> bool {
        match Self::parse(ip) {
            Some(ip) => Self::is_public_ip(ip),
            None => false,
        }
    }

    /// Like [`is_public`](Self::is_public), for a parsed address.
    pub fn is_public_ip(ip: IpAddr) -> bool {
        match ip {
            IpAddr::V4(ip) => !in_v4_networks(ip),
            IpAddr::V6(ip) => match embedded_ipv4(ip) {
                Some(embedded) => !in_v4_networks(embedded),
                None => !IPV6_NETWORKS.iter().any(|(network, bits)| in_v6(ip, *network, *bits)),
            },
        }
    }

    /// The canonical text of an address, accepting the forms `inet_aton()` reads
    /// (`0x7f.1`, `2130706433`, `0177.0.0.1`) and IPv6 in brackets.
    pub fn canonical(value: &str) -> Option<String> {
        Self::parse(value).map(|ip| ip.to_string())
    }

    /// Parse an address in any of the forms [`canonical`](Self::canonical) accepts.
    pub fn parse(value: &str) -> Option<IpAddr> {
        let value = value
            .strip_prefix('[')
            .and_then(|value| value.strip_suffix(']'))
            .unwrap_or(value);

        if value.is_empty() {
            return None;
        }

        if let Ok(ip) = value.parse::<IpAddr>() {
            return Some(ip);
        }

        inet_aton(value).map(IpAddr::V4)
    }

    /// Whether two addresses are the same, treating IPv4-mapped IPv6 as IPv4.
    pub fn equals(left: &str, right: &str) -> bool {
        match (Self::parse(left), Self::parse(right)) {
            (Some(left), Some(right)) => left == right || (as_ipv4(left).is_some() && as_ipv4(left) == as_ipv4(right)),
            _ => false,
        }
    }
}

fn in_v4_networks(ip: Ipv4Addr) -> bool {
    IPV4_NETWORKS.iter().any(|(network, bits)| {
        let mask = if *bits == 0 {
            0
        } else {
            u32::MAX << (32 - u32::from(*bits))
        };
        u32::from(ip) & mask == u32::from(*network) & mask
    })
}

fn in_v6(ip: Ipv6Addr, network: Ipv6Addr, bits: u8) -> bool {
    let mask = if bits == 0 {
        0
    } else {
        u128::MAX << (128 - u32::from(bits))
    };
    u128::from(ip) & mask == u128::from(network) & mask
}

fn embedded_ipv4(ip: Ipv6Addr) -> Option<Ipv4Addr> {
    let octets = ip.octets();
    let last = Ipv4Addr::new(octets[12], octets[13], octets[14], octets[15]);

    // IPv4-mapped (::ffff:0:0/96).
    if octets[..12] == [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff] {
        return Some(last);
    }

    // NAT64 well-known prefix 64:ff9b::/96.
    if octets[..12] == [0, 0x64, 0xff, 0x9b, 0, 0, 0, 0, 0, 0, 0, 0] {
        return Some(last);
    }

    // 6to4, 2002::/16. The IPv4 address occupies bits 16-47.
    if octets[..2] == [0x20, 0x02] {
        return Some(Ipv4Addr::new(octets[2], octets[3], octets[4], octets[5]));
    }

    // Deprecated IPv4-compatible addresses, ::/96.
    if octets[..12] == [0; 12] {
        return Some(last);
    }

    None
}

fn as_ipv4(ip: IpAddr) -> Option<Ipv4Addr> {
    match ip {
        IpAddr::V4(ip) => Some(ip),
        IpAddr::V6(ip) => ip.to_ipv4_mapped(),
    }
}

fn inet_aton(host: &str) -> Option<Ipv4Addr> {
    static FORM: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^(?:0x[0-9a-f]+|\d+)(?:\.(?:0x[0-9a-f]+|\d+)){0,3}$").unwrap());

    if !FORM.is_match(host) {
        return None;
    }

    let numbers: Vec<u64> = host.split('.').map(component).collect::<Option<_>>()?;

    let value: u64 = match numbers.as_slice() {
        [a] => *a,
        [a, b] if *a <= 255 && *b <= 0xFF_FFFF => (a << 24) | b,
        [a, b, c] if *a <= 255 && *b <= 255 && *c <= 0xFFFF => (a << 24) | (b << 16) | c,
        [a, b, c, d] if [a, b, c, d].iter().all(|part| **part <= 255) => (a << 24) | (b << 16) | (c << 8) | d,
        _ => return None,
    };

    u32::try_from(value).ok().map(Ipv4Addr::from)
}

fn component(part: &str) -> Option<u64> {
    if part.is_empty() {
        return None;
    }

    if let Some(hex) = part.strip_prefix("0x").or_else(|| part.strip_prefix("0X")) {
        if hex.is_empty() || hex.len() > 8 {
            return None;
        }
        return u64::from_str_radix(hex, 16).ok();
    }

    if part.len() > 1 && part.starts_with('0') {
        if part.len() > 11 {
            return None;
        }
        return u64::from_str_radix(part, 8).ok();
    }

    if part.len() > 10 {
        return None;
    }

    part.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_and_reserved_addresses_are_not_public() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.50.202",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "::1",
            "fe80::1",
            "fd00::1",
            "::ffff:127.0.0.1",
            "64:ff9b::a00:1",
            "2002:7f00:1::",
            "2001::1",
            "[::1]",
        ] {
            assert!(!IpClassifier::is_public(ip), "{ip}");
        }

        for ip in ["8.8.8.8", "190.153.105.250", "2606:4700:4700::1111", "::ffff:8.8.8.8"] {
            assert!(IpClassifier::is_public(ip), "{ip}");
        }
    }

    #[test]
    fn inet_aton_forms_are_canonical() {
        assert_eq!(IpClassifier::canonical("0x7f.1").as_deref(), Some("127.0.0.1"));
        assert_eq!(IpClassifier::canonical("2130706433").as_deref(), Some("127.0.0.1"));
        assert_eq!(IpClassifier::canonical("0177.0.0.1").as_deref(), Some("127.0.0.1"));
        assert_eq!(IpClassifier::canonical("example.com"), None);
        assert!(IpClassifier::equals("::ffff:8.8.8.8", "8.8.8.8"));
    }
}
