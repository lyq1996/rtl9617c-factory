use crate::mac::offset as mac_offset;
use crate::xml::field;

pub struct Radio {
    pub wlan_index: u32,
}

pub const RADIO0_5G: Radio = Radio { wlan_index: 0 };
pub const RADIO1_2G: Radio = Radio { wlan_index: 1 };
pub const FLASH_CALIBRATION_LEN: usize = 0x11c;

const TSSI_CCK_GROUPS: usize = 6;
const TSSI_2G_GROUPS: usize = 5;
const TSSI_5G_GROUPS: usize = 14;
const MAX_XCAP_AX: u8 = 0x7f;

fn byte_field(hs: &str, key: &str) -> Result<u8, String> {
    let value = field(hs, key)?;
    let parsed = value
        .trim()
        .trim_start_matches("0x")
        .parse::<u32>()
        .map_err(|_| format!("invalid numeric field {key}: {value}"))?;
    u8::try_from(parsed).map_err(|_| format!("field {key} out of byte range: {value}"))
}

fn hex_bytes_field(hs: &str, key: &str, expected: usize) -> Result<Vec<u8>, String> {
    let value = field(hs, key)?;
    let bytes = value
        .split(',')
        .map(|part| {
            u8::from_str_radix(part.trim(), 16).map_err(|_| format!("invalid hex field {key}: {value}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if bytes.len() != expected {
        return Err(format!("{key} has {} values, expected {expected}", bytes.len()));
    }
    Ok(bytes)
}

pub fn flash_calibration(hs: &str, radio: &Radio, base_mac: [u8; 6]) -> Result<Vec<u8>, String> {
    let mut data = Vec::with_capacity(FLASH_CALIBRATION_LEN);
    data.extend_from_slice(b"TYFC0003");
    for key in [
        "HW_RX_GAINGAP_2G_CCK_AB",
        "HW_RX_GAINGAP_2G_OFDM_AB",
        "HW_RX_GAINGAP_5GL_AB",
        "HW_RX_GAINGAP_5GM_AB",
        "HW_RX_GAINGAP_5GH_AB",
    ] {
        data.push(byte_field(hs, key)?);
    }
    for path in ["A", "B"] {
        data.push(byte_field(hs, &format!("HW_THERMAL_{path}_WLAN{}", radio.wlan_index))?);
    }
    let xcap = byte_field(hs, &format!("HW_XCAP_WLAN{}_AX", radio.wlan_index))?;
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
            data.extend_from_slice(&hex_bytes_field(hs, &format!("HW_{band}_TSSI_{path}"), count)?);
        }
    }
    let address = mac_offset(base_mac, 2 - radio.wlan_index);
    data.extend_from_slice(&address);
    for kind in ["GAIN", "CW"] {
        for path in ["A", "B"] {
            for (band, count) in [
                ("2G_CCK", TSSI_CCK_GROUPS),
                ("2G", TSSI_2G_GROUPS),
                ("5G", TSSI_5G_GROUPS),
            ] {
                data.extend_from_slice(&hex_bytes_field(
                    hs,
                    &format!("HW_{band}_TSSI_{kind}_DIFF_{path}"),
                    count,
                )?);
            }
        }
    }
    let slope = hex_bytes_field(hs, "HW_5G_TSSI_CW_DIFF_A", TSSI_5G_GROUPS)?[TSSI_5G_GROUPS - 1];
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

#[cfg(test)]
mod tests {
    use super::*;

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
        let doc = r#"<Value Name="HW_2G_CCK_TSSI_A" Value="fe,fe,09,04,04,04"/>"#;
        assert_eq!(
            hex_bytes_field(doc, "HW_2G_CCK_TSSI_A", 6).unwrap(),
            vec![0xfe, 0xfe, 0x09, 0x04, 0x04, 0x04]
        );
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
}
