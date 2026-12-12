use crate::env::EnvSet;
use crate::layout::{section_mac, section_mac_count, section_string, Section};
use crate::mac;

fn non_empty_env(env: &EnvSet, key: &str) -> Option<String> {
    env.get(key)
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn vendor_from_pon_sn(sn: &str) -> Option<String> {
    let bytes = sn.as_bytes();
    if bytes.len() == 12 && bytes[..4].iter().all(|b| b.is_ascii_graphic()) {
        return std::str::from_utf8(&bytes[..4]).ok().map(str::to_string);
    }
    if bytes.len() == 16 && bytes.iter().all(u8::is_ascii_hexdigit) {
        let mut decoded = [0u8; 4];
        for i in 0..4 {
            let pair = std::str::from_utf8(&bytes[i * 2..i * 2 + 2]).ok()?;
            decoded[i] = u8::from_str_radix(pair, 16).ok()?;
            if !decoded[i].is_ascii_graphic() {
                return None;
            }
        }
        return std::str::from_utf8(&decoded).ok().map(str::to_string);
    }
    None
}

fn oam_model_from_product_class(product: &str) -> Option<String> {
    let base = product.split('-').next().unwrap_or(product).trim();
    let ascii: String = base.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if ascii.is_empty() {
        return None;
    }
    if ascii.len() <= 4 {
        Some(ascii)
    } else {
        Some(ascii[ascii.len() - 4..].to_string())
    }
}

fn format_omcc_version(raw: &str) -> Option<String> {
    let text = raw.trim();
    if text.is_empty() {
        return None;
    }
    let val = if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        u8::from_str_radix(hex, 16).ok()?
    } else {
        text.parse::<u8>().ok()?
    };
    if val == 0 {
        return None;
    }
    Some(format!("0x{val:02x}"))
}

pub fn extract(env: &EnvSet) -> Result<Vec<Section>, String> {
    extract_with_base_mac(env).map(|(_, sections)| sections)
}

pub fn extract_with_base_mac(env: &EnvSet) -> Result<([u8; 6], Vec<Section>), String> {
    let required = ["kp_ucaBaseMacAddr", "kp_ulNumMacAddrs", "kp_szXponSN"];
    for key in required {
        if env.get(key).is_none() {
            return Err(format!("keyparam {key} is missing from the environment"));
        }
    }
    let base_mac = mac::parse(env.get("kp_ucaBaseMacAddr").unwrap())?;
    mac::validate_unicast(base_mac)?;
    let mac_count = env
        .get("kp_ulNumMacAddrs")
        .unwrap()
        .trim()
        .parse::<u32>()
        .map_err(|e| format!("invalid kp_ulNumMacAddrs: {e}"))?;
    let pon_sn = env.get("kp_szXponSN").unwrap().trim();
    let mut out = vec![
        section_mac_count("BASE_MAC", base_mac, mac_count),
        section_mac("EPON_MAC", base_mac),
        section_string("PON_SN", pon_sn)?,
    ];
    if let Some(device_sn) = non_empty_env(env, "kp_szSerialNumber") {
        out.push(section_string("DEVICE_SN", &device_sn)?);
    }
    if let Some(vendor_id) = non_empty_env(env, "kp_szPonVendorId")
        .or_else(|| vendor_from_pon_sn(pon_sn))
        .or_else(|| non_empty_env(env, "kp_szVendor").map(|v| v.chars().take(4).collect()))
    {
        out.push(section_string("PON_VENDOR_ID", &vendor_id)?);
    }
    let product_class = non_empty_env(env, "kp_szProductClass");
    if let Some(oam_model) = non_empty_env(env, "kp_szOamModel")
        .or_else(|| product_class.as_deref().and_then(oam_model_from_product_class))
    {
        out.push(section_string("OAM_MODEL", &oam_model)?);
    }
    if let Some(ref equipment_id) = product_class {
        out.push(section_string("EQUIPMENT_ID", equipment_id)?);
    }
    if let Some(hw_ver) = non_empty_env(env, "kp_szHwVersion") {
        out.push(section_string("HARDWARE_VERSION", &hw_ver)?);
    }
    let active_sw_key = match env.get("sw_active").map(str::trim) {
        Some("1") => ("sw_version1", "sw_version0"),
        _ => ("sw_version0", "sw_version1"),
    };
    if let Some(sw_ver) = non_empty_env(env, active_sw_key.0)
        .or_else(|| non_empty_env(env, active_sw_key.1))
    {
        out.push(section_string("SOFTWARE_VERSION", &sw_ver)?);
    }
    if let Some(omcc_ver) = non_empty_env(env, "omcc_version")
        .as_deref()
        .and_then(format_omcc_version)
    {
        out.push(section_string("OMCC_VERSION", &omcc_ver)?);
    }
    Ok((base_mac, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_vendor_and_oam_model() {
        assert_eq!(vendor_from_pon_sn("YHTC12345678").as_deref(), Some("YHTC"));
        assert_eq!(vendor_from_pon_sn("5948544312345678").as_deref(), Some("YHTC"));
        assert_eq!(oam_model_from_product_class("PT1500-H10").as_deref(), Some("1500"));
        assert_eq!(oam_model_from_product_class("PT1570-H10-CU").as_deref(), Some("1570"));
        assert_eq!(format_omcc_version("128").as_deref(), Some("0x80"));
        assert_eq!(format_omcc_version("0xB2").as_deref(), Some("0xb2"));
    }
}
