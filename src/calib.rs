use crate::env::EnvSet;
use crate::mac::offset as mac_offset;
use crate::xml::optional_field;

pub struct Radio {
    pub wlan_index: u32,
    pub mac_delta: u32,
}

pub const RADIO0_5G: Radio = Radio {
    wlan_index: 0,
    mac_delta: 2,
};
pub const RADIO1_2G: Radio = Radio {
    wlan_index: 1,
    mac_delta: 1,
};
pub const FLASH_CALIBRATION_LEN: usize = 0x11c;

const TSSI_CCK_GROUPS: usize = 6;
const TSSI_2G_GROUPS: usize = 5;
const TSSI_5G_GROUPS: usize = 14;
const MAX_XCAP_AX: u8 = 0x7f;

fn parse_byte(key: &str, value: &str) -> Result<u8, String> {
    let trimmed = value.trim();
    let parsed = if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        if hex.starts_with('+') {
            return Err(format!("invalid numeric field {key}: {value}"));
        }
        u32::from_str_radix(hex, 16)
    } else {
        if trimmed.starts_with('+') {
            return Err(format!("invalid numeric field {key}: {value}"));
        }
        trimmed.parse::<u32>()
    }
    .map_err(|_| format!("invalid numeric field {key}: {value}"))?;
    u8::try_from(parsed).map_err(|_| format!("field {key} out of byte range: {value}"))
}

fn parse_hex_bytes(key: &str, value: &str, expected: usize) -> Result<Vec<u8>, String> {
    let parts: Vec<&str> = if value.contains(',') {
        value.split(',').map(str::trim).collect()
    } else {
        value.split_ascii_whitespace().collect()
    };
    let bytes = parts
        .into_iter()
        .map(|part| {
            u8::from_str_radix(part, 16).map_err(|_| format!("invalid hex field {key}: {value}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if bytes.len() != expected {
        return Err(format!("{key} has {} values, expected {expected}", bytes.len()));
    }
    Ok(bytes)
}

fn required_field<F>(get: &mut F, key: &str) -> Result<String, String>
where
    F: FnMut(&str) -> Option<String>,
{
    get(key).ok_or_else(|| format!("missing factory field: {key}"))
}

fn encode_calibration<F>(
    mut get: F,
    radio: &Radio,
    base_mac: [u8; 6],
    require_tssi_diff: bool,
) -> Result<Vec<u8>, String>
where
    F: FnMut(&str) -> Option<String>,
{
    let mut data = Vec::with_capacity(FLASH_CALIBRATION_LEN);
    data.extend_from_slice(b"TYFC0003");
    for key in [
        "HW_RX_GAINGAP_2G_CCK_AB",
        "HW_RX_GAINGAP_2G_OFDM_AB",
        "HW_RX_GAINGAP_5GL_AB",
        "HW_RX_GAINGAP_5GM_AB",
        "HW_RX_GAINGAP_5GH_AB",
    ] {
        let value = required_field(&mut get, key)?;
        data.push(parse_byte(key, &value)?);
    }
    for path in ["A", "B"] {
        let key = format!("HW_THERMAL_{path}_WLAN{}", radio.wlan_index);
        let value = required_field(&mut get, &key)?;
        data.push(parse_byte(&key, &value)?);
    }
    let xcap_key = format!("HW_XCAP_WLAN{}_AX", radio.wlan_index);
    let xcap = parse_byte(&xcap_key, &required_field(&mut get, &xcap_key)?)?;
    if xcap > MAX_XCAP_AX {
        return Err(format!(
            "HW_XCAP_WLAN{}_AX out of range: {xcap} > {MAX_XCAP_AX}",
            radio.wlan_index
        ));
    }
    data.push(xcap);
    for (band, count) in [
        ("2G_CCK", TSSI_CCK_GROUPS),
        ("2G_BW40_1S", TSSI_2G_GROUPS),
        ("5G_BW40_1S", TSSI_5G_GROUPS),
    ] {
        for path in ["A", "B"] {
            let key = format!("HW_{band}_TSSI_{path}");
            let value = required_field(&mut get, &key)?;
            data.extend_from_slice(&parse_hex_bytes(&key, &value, count)?);
        }
    }
    let address = mac_offset(base_mac, radio.mac_delta);
    data.extend_from_slice(&address);
    for kind in ["GAIN", "CW"] {
        for path in ["A", "B"] {
            for (band, count) in [
                ("2G_CCK", TSSI_CCK_GROUPS),
                ("2G", TSSI_2G_GROUPS),
                ("5G", TSSI_5G_GROUPS),
            ] {
                let key = format!("HW_{band}_TSSI_{kind}_DIFF_{path}");
                match get(&key) {
                    Some(value) => data.extend_from_slice(&parse_hex_bytes(&key, &value, count)?),
                    None if !require_tssi_diff => data.extend(std::iter::repeat(0u8).take(count)),
                    None => return Err(format!("missing factory field: {key}")),
                }
            }
        }
    }
    let slope = match get("HW_5G_TSSI_CW_DIFF_A") {
        Some(value) => parse_hex_bytes("HW_5G_TSSI_CW_DIFF_A", &value, TSSI_5G_GROUPS)?
            [TSSI_5G_GROUPS - 1],
        None if !require_tssi_diff => 0,
        None => return Err("missing factory field: HW_5G_TSSI_CW_DIFF_A".to_string()),
    };
    for seed in [0u8, slope] {
        for width in 0u8..4 {
            for _ in 0..TSSI_5G_GROUPS {
                data.push(if width == 1 { 0 } else { seed });
            }
        }
    }
    if data.len() != FLASH_CALIBRATION_LEN {
        return Err(format!(
            "unexpected calibration length {} != {FLASH_CALIBRATION_LEN}",
            data.len()
        ));
    }
    Ok(data)
}

pub fn flash_calibration(hs: &str, radio: &Radio, base_mac: [u8; 6]) -> Result<Vec<u8>, String> {
    encode_calibration(|key| optional_field(hs, key), radio, base_mac, true)
}

pub fn flash_calibration_nvcfg(
    cfg: &EnvSet,
    radio: &Radio,
    base_mac: [u8; 6],
) -> Result<Vec<u8>, String> {
    encode_calibration(
        |key| cfg.get(key).map(str::to_string),
        radio,
        base_mac,
        false,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn sample_hs(xcap: &str) -> String {
        let value = |key: &str, data: &str| format!(r#"<Value Name="{key}" Value="{data}"/>"#);
        let mut hs = String::new();
        for key in [
            "HW_RX_GAINGAP_2G_CCK_AB",
            "HW_RX_GAINGAP_2G_OFDM_AB",
            "HW_RX_GAINGAP_5GL_AB",
            "HW_RX_GAINGAP_5GM_AB",
            "HW_RX_GAINGAP_5GH_AB",
            "HW_THERMAL_A_WLAN0",
            "HW_THERMAL_B_WLAN0",
        ] {
            hs.push_str(&value(key, "0"));
        }
        hs.push_str(&value("HW_XCAP_WLAN0_AX", xcap));
        for path in ["A", "B"] {
            for (name, band, count) in [
                ("2G_CCK", "2G_CCK", 6),
                ("2G_BW40_1S", "2G", 5),
                ("5G_BW40_1S", "5G", 14),
            ] {
                let groups = vec!["00"; count].join(",");
                hs.push_str(&value(&format!("HW_{name}_TSSI_{path}"), &groups));
                for kind in ["GAIN", "CW"] {
                    hs.push_str(&value(&format!("HW_{band}_TSSI_{kind}_DIFF_{path}"), &groups));
                }
            }
        }
        hs
    }

    #[test]
    fn hex_lists() {
        assert_eq!(
            parse_hex_bytes("HW_2G_CCK_TSSI_A", "fe,fe,09,04,04,04", 6).unwrap(),
            vec![0xfe, 0xfe, 0x09, 0x04, 0x04, 0x04]
        );
        assert_eq!(
            parse_hex_bytes("HW_2G_CCK_TSSI_A", "FE FE FC F8 F8 F8", 6).unwrap(),
            vec![0xfe, 0xfe, 0xfc, 0xf8, 0xf8, 0xf8]
        );
    }

    #[test]
    fn byte_field_parses_hex_and_decimal() {
        assert_eq!(parse_byte("HW_RX_GAINGAP_5GL_AB", "0x0E").unwrap(), 14);
        assert_eq!(parse_byte("HW_RX_GAINGAP_5GM_AB", "0x10").unwrap(), 16);
        assert_eq!(parse_byte("HW_XCAP_WLAN0_AX", "0x7f").unwrap(), 127);
        assert_eq!(parse_byte("HW_RX_GAINGAP_2G_CCK_AB", "0xFF").unwrap(), 255);
        assert_eq!(parse_byte("HW_XCAP_WLAN0_AX", "0X1A").unwrap(), 26);
        assert_eq!(parse_byte("HW_XCAP_WLAN0_AX", " 42 ").unwrap(), 42);
        assert!(parse_byte("HW_XCAP_WLAN0_AX", "0x100").is_err());
        assert!(parse_byte("HW_XCAP_WLAN0_AX", "256").is_err());
        assert!(parse_byte("HW_XCAP_WLAN0_AX", "0x").is_err());
        assert!(parse_byte("HW_XCAP_WLAN0_AX", "0x+10").is_err());
        assert!(parse_byte("HW_XCAP_WLAN0_AX", "+10").is_err());
    }

    #[test]
    fn rejects_wrong_group_lengths_even_when_total_is_unchanged() {
        let value = |key: &str, data: &str| format!(r#"<Value Name="{key}" Value="{data}"/>"#);
        let hs = sample_hs("0");
        let mac = [2, 0, 0, 0, 0, 0x10];
        let valid = flash_calibration(&hs, &RADIO0_5G, mac).unwrap();
        assert_eq!(valid.len(), FLASH_CALIBRATION_LEN);
        assert_eq!(&valid[0x42..0x48], &[2, 0, 0, 0, 0, 0x12]);

        let original_len = hs.len();
        let mut shifted = hs;
        for (path, count) in [("A", 5), ("B", 7)] {
            let key = format!("HW_2G_CCK_TSSI_{path}");
            shifted = shifted.replace(
                &value(&key, "00,00,00,00,00,00"),
                &value(&key, &vec!["00"; count].join(",")),
            );
        }
        assert_eq!(shifted.len(), original_len);
        assert_eq!(
            flash_calibration(&shifted, &RADIO0_5G, mac).unwrap_err(),
            "HW_2G_CCK_TSSI_A has 5 values, expected 6"
        );
    }

    #[test]
    fn rejects_out_of_range_xcap() {
        let hs = sample_hs("128");
        let mac = [2, 0, 0, 0, 0, 0x10];
        assert!(flash_calibration(&hs, &RADIO0_5G, mac).is_err());
    }

    #[test]
    fn encodes_nvcfg_calibration_without_diff_tables() {
        let cfg = EnvSet {
            variables: BTreeMap::from([
                ("HW_RX_GAINGAP_2G_CCK_AB".into(), "0xFF".into()),
                ("HW_RX_GAINGAP_2G_OFDM_AB".into(), "0xFF".into()),
                ("HW_RX_GAINGAP_5GL_AB".into(), "0x0E".into()),
                ("HW_RX_GAINGAP_5GM_AB".into(), "0x0E".into()),
                ("HW_RX_GAINGAP_5GH_AB".into(), "0x1F".into()),
                ("HW_THERMAL_A_WLAN1".into(), "39".into()),
                ("HW_THERMAL_B_WLAN1".into(), "38".into()),
                ("HW_XCAP_WLAN1_AX".into(), "91".into()),
                ("HW_2G_CCK_TSSI_A".into(), "FE FE FC F8 F8 F8".into()),
                ("HW_2G_CCK_TSSI_B".into(), "F8 F8 F6 F4 F4 F4".into()),
                ("HW_2G_BW40_1S_TSSI_A".into(), "FA FA FB FB FB".into()),
                ("HW_2G_BW40_1S_TSSI_B".into(), "F6 F6 F5 F5 F5".into()),
                (
                    "HW_5G_BW40_1S_TSSI_A".into(),
                    "08 0B 0C 0B 0C 0B 07 08 0C 0C 08 06 05 08".into(),
                ),
                (
                    "HW_5G_BW40_1S_TSSI_B".into(),
                    "F3 F4 F6 F9 F1 F7 F2 F1 F1 F1 FD FE FE FB".into(),
                ),
            ]),
        };
        let radio = Radio {
            wlan_index: 1,
            mac_delta: 2,
        };
        let base_mac = [0xfc, 0x34, 0xe2, 0xd0, 0x4c, 0x2c];
        let blob = flash_calibration_nvcfg(&cfg, &radio, base_mac).unwrap();
        assert_eq!(blob.len(), FLASH_CALIBRATION_LEN);
        assert_eq!(&blob[0..8], b"TYFC0003");
        assert_eq!(&blob[0x08..0x0d], &[0xff, 0xff, 0x0e, 0x0e, 0x1f]);
        assert_eq!(&blob[0x0d..0x10], &[39, 38, 91]);
        assert_eq!(&blob[0x10..0x16], &[0xfe, 0xfe, 0xfc, 0xf8, 0xf8, 0xf8]);
        assert_eq!(&blob[0x42..0x48], &[0xfc, 0x34, 0xe2, 0xd0, 0x4c, 0x2e]);
        assert!(blob[0x48..0x11c].iter().all(|&b| b == 0));
    }
}
