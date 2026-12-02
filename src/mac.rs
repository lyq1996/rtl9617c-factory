pub fn parse(value: &str) -> Result<[u8; 6], String> {
    let hex: String = value.chars().filter(|c| *c != ':').collect();
    if hex.len() != 12 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("invalid MAC value: {value}"));
    }
    let mut mac = [0u8; 6];
    for (i, byte) in mac.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).map_err(|e| e.to_string())?;
    }
    Ok(mac)
}

pub fn offset(base: [u8; 6], delta: u32) -> [u8; 6] {
    let value = u64::from(base[0]) << 40
        | u64::from(base[1]) << 32
        | u64::from(base[2]) << 24
        | u64::from(base[3]) << 16
        | u64::from(base[4]) << 8
        | u64::from(base[5]);
    let shifted = value + u64::from(delta);
    [
        (shifted >> 40) as u8,
        (shifted >> 32) as u8,
        (shifted >> 24) as u8,
        (shifted >> 16) as u8,
        (shifted >> 8) as u8,
        shifted as u8,
    ]
}

pub fn validate_unicast(mac: [u8; 6]) -> Result<(), String> {
    if mac == [0; 6] || mac[0] & 1 != 0 {
        return Err(format!("invalid unicast MAC: {}", format(mac)));
    }
    Ok(())
}

pub fn format(mac: [u8; 6]) -> String {
    format!(
        "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
        mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mac_formats() {
        assert_eq!(
            parse("d0:5b:cb:9c:9b:f0").unwrap(),
            [0xd0, 0x5b, 0xcb, 0x9c, 0x9b, 0xf0]
        );
        assert_eq!(
            parse("d05bcb9c9bf0").unwrap(),
            [0xd0, 0x5b, 0xcb, 0x9c, 0x9b, 0xf0]
        );
        assert!(parse("d05bcb9c9b").is_err());
        assert!(parse("zz5bcb9c9bf0").is_err());
    }

    #[test]
    fn offsets_with_carry() {
        let base = [0xd0, 0x5b, 0xcb, 0x9c, 0x9b, 0xf0];
        assert_eq!(offset(base, 2), [0xd0, 0x5b, 0xcb, 0x9c, 0x9b, 0xf2]);
        let max = [0x00, 0x00, 0x00, 0x00, 0x00, 0xff];
        assert_eq!(offset(max, 2), [0x00, 0x00, 0x00, 0x00, 0x01, 0x01]);
    }

    #[test]
    fn validates_unicast() {
        assert!(validate_unicast([0xd0, 0x5b, 0xcb, 0x9c, 0x9b, 0xf0]).is_ok());
        assert!(validate_unicast([0; 6]).is_err());
        assert!(validate_unicast([0x01, 0x00, 0x00, 0x00, 0x00, 0x01]).is_err());
    }
}
