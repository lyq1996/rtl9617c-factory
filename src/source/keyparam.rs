use crate::env::EnvSet;
use crate::layout::{section_mac, section_mac_count, section_string, Section};
use crate::mac;

pub fn extract(env: &EnvSet) -> Result<Vec<Section>, String> {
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
    let mut out = vec![
        section_mac_count("BASE_MAC", base_mac, mac_count),
        section_mac("EPON_MAC", base_mac),
        section_string("PON_SN", env.get("kp_szXponSN").unwrap())?,
    ];
    if let Some(device_sn) = env.get("kp_szSerialNumber").filter(|v| !v.is_empty()) {
        out.push(section_string("DEVICE_SN", device_sn)?);
    }
    Ok(out)
}
