use crate::calib::{flash_calibration_nvcfg, Radio};
use crate::env::EnvSet;
use crate::layout::Section;

const FEM_EFEM: u32 = 238;
const FEM_IFEM: u32 = 17;

fn parse_fem_type(cfg: &EnvSet, key: &str) -> Option<u32> {
    let trimmed = cfg.get(key)?.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).ok()
    } else {
        trimmed.parse::<u32>().ok()
    }
}

/// On Youhua PT1570-H10-CT stock firmware, `wlmngr2` maps `wlan0` to 2.4 GHz
/// (`HW_WLAN0_FEM_TYPE=17`, iFEM) and `wlan1` to 5 GHz (`HW_WLAN1_FEM_TYPE=238`,
/// eFEM), opposite to the Realtek CU XML order where `wlan0` is 5 GHz and
/// `wlan1` is 2.4 GHz. OpenWrt factory layout always places 5 GHz at
/// `WIFI_CAL_RADIO0` (`0x2000`, `base_mac + 2`) and 2.4 GHz at `WIFI_CAL_RADIO1`
/// (`0x3000`, `base_mac + 1`).
fn radio_wlan_indices(cfg: &EnvSet) -> (u32, u32) {
    let fem0 = parse_fem_type(cfg, "HW_WLAN0_FEM_TYPE");
    let fem1 = parse_fem_type(cfg, "HW_WLAN1_FEM_TYPE");
    if fem0 == Some(FEM_EFEM) && fem1 == Some(FEM_IFEM) {
        (0, 1)
    } else {
        (1, 0)
    }
}

pub fn extract_wifi_sections(cfg: &EnvSet, base_mac: [u8; 6]) -> Result<Vec<Section>, String> {
    let (wlan_5g, wlan_2g) = radio_wlan_indices(cfg);
    let radio0_5g = Radio {
        wlan_index: wlan_5g,
        mac_delta: 2,
    };
    let radio1_2g = Radio {
        wlan_index: wlan_2g,
        mac_delta: 1,
    };
    Ok(vec![
        Section {
            name: "WIFI_CAL_RADIO0",
            data: flash_calibration_nvcfg(cfg, &radio0_5g, base_mac)?,
        },
        Section {
            name: "WIFI_CAL_RADIO1",
            data: flash_calibration_nvcfg(cfg, &radio1_2g, base_mac)?,
        },
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calib::FLASH_CALIBRATION_LEN;
    use std::collections::BTreeMap;

    fn sample_ct_nvcfg(fem0: &str, fem1: &str) -> EnvSet {
        EnvSet {
            variables: BTreeMap::from([
                ("HW_WLAN0_FEM_TYPE".into(), fem0.into()),
                ("HW_WLAN1_FEM_TYPE".into(), fem1.into()),
                ("HW_THERMAL_A_WLAN0".into(), "27".into()),
                ("HW_THERMAL_B_WLAN0".into(), "26".into()),
                ("HW_XCAP_WLAN0_AX".into(), "64".into()),
                ("HW_THERMAL_A_WLAN1".into(), "39".into()),
                ("HW_THERMAL_B_WLAN1".into(), "38".into()),
                ("HW_XCAP_WLAN1_AX".into(), "91".into()),
                ("HW_RX_GAINGAP_2G_CCK_AB".into(), "0xFF".into()),
                ("HW_RX_GAINGAP_2G_OFDM_AB".into(), "0xFF".into()),
                ("HW_RX_GAINGAP_5GL_AB".into(), "0x0E".into()),
                ("HW_RX_GAINGAP_5GM_AB".into(), "0x0E".into()),
                ("HW_RX_GAINGAP_5GH_AB".into(), "0x1F".into()),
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
        }
    }

    #[test]
    fn maps_ct_wlan1_to_radio0_5g_and_wlan0_to_radio1_2g() {
        let cfg = sample_ct_nvcfg("17", "238");
        let base_mac = [0xfc, 0x34, 0xe2, 0xd0, 0x4c, 0x2c];
        let sections = extract_wifi_sections(&cfg, base_mac).unwrap();
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].name, "WIFI_CAL_RADIO0");
        assert_eq!(sections[0].data.len(), FLASH_CALIBRATION_LEN);
        assert_eq!(&sections[0].data[0x0d..0x10], &[39, 38, 91]);
        assert_eq!(&sections[0].data[0x42..0x48], &[0xfc, 0x34, 0xe2, 0xd0, 0x4c, 0x2e]);

        assert_eq!(sections[1].name, "WIFI_CAL_RADIO1");
        assert_eq!(sections[1].data.len(), FLASH_CALIBRATION_LEN);
        assert_eq!(&sections[1].data[0x0d..0x10], &[27, 26, 64]);
        assert_eq!(&sections[1].data[0x42..0x48], &[0xfc, 0x34, 0xe2, 0xd0, 0x4c, 0x2d]);
    }

    #[test]
    fn supports_unswapped_fem_orientation() {
        let cfg = sample_ct_nvcfg("238", "17");
        let base_mac = [0x68, 0x7d, 0x00, 0x38, 0x23, 0xa4];
        let sections = extract_wifi_sections(&cfg, base_mac).unwrap();
        assert_eq!(&sections[0].data[0x0d..0x10], &[27, 26, 64]);
        assert_eq!(&sections[0].data[0x42..0x48], &[0x68, 0x7d, 0x00, 0x38, 0x23, 0xa6]);
        assert_eq!(&sections[1].data[0x0d..0x10], &[39, 38, 91]);
        assert_eq!(&sections[1].data[0x42..0x48], &[0x68, 0x7d, 0x00, 0x38, 0x23, 0xa5]);
    }
}
