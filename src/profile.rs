use crate::env::EnvSet;
use crate::layout::{section_string, Section};
use crate::source::{keyparam, nvcfg, realtek};
use crate::ubi::Image as UbiImage;
use crate::xml::optional_field;

pub struct Input<'a> {
    pub env: Option<&'a EnvSet>,
    pub static_conf: Option<&'a EnvSet>,
    pub device: Option<&'a UbiImage>,
}

impl<'a> Input<'a> {
    fn env(&self) -> Result<&'a EnvSet, String> {
        self.env
            .ok_or_else(|| "U-Boot environment is required".to_string())
    }

    fn static_conf(&self) -> Result<&'a EnvSet, String> {
        self.static_conf
            .ok_or_else(|| "static_conf (NV_CFG) partition is required".to_string())
    }

    fn device(&self) -> Result<&'a UbiImage, String> {
        self.device
            .ok_or_else(|| "UBI device image is required".to_string())
    }
}

pub struct Model {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub image_size: usize,
    pub requires_env: bool,
    pub requires_static_conf: bool,
    pub requires_device: bool,
    pub extract: fn(&Input<'_>) -> Result<Vec<Section>, String>,
}

pub const MODELS: &[Model] = &[
    Model {
        name: "tianyi-tyfza1-2p5g",
        aliases: &[],
        image_size: 0x0080_0000,
        requires_env: false,
        requires_static_conf: false,
        requires_device: true,
        extract: extract_tianyi_tyfza1_fpga,
    },
    Model {
        name: "tianyi-tyfza1-4ge",
        aliases: &[],
        image_size: 0x0080_0000,
        requires_env: false,
        requires_static_conf: false,
        requires_device: true,
        extract: extract_tianyi_tyfza1_fpga,
    },
    Model {
        name: "tianyi-tyfza1-2p5g-asic",
        aliases: &[],
        image_size: 0x0080_0000,
        requires_env: false,
        requires_static_conf: false,
        requires_device: true,
        extract: extract_tianyi_tyfza1_asic,
    },
    Model {
        name: "tianyi-tyfza1-4ge-asic",
        aliases: &[],
        image_size: 0x0080_0000,
        requires_env: false,
        requires_static_conf: false,
        requires_device: true,
        extract: extract_tianyi_tyfza1_asic,
    },
    Model {
        name: "tianyi-tyfca1-2p5g",
        aliases: &[],
        image_size: 0x0001_0000,
        requires_env: false,
        requires_static_conf: false,
        requires_device: true,
        extract: extract_tianyi_tyfca1_2p5g,
    },
    Model {
        name: "youhua-pt1500-h10-ct-2p5g",
        aliases: &["youhua-pt1500-h10-2p5g"],
        image_size: 0x0001_0000,
        requires_env: true,
        requires_static_conf: false,
        requires_device: false,
        extract: extract_youhua_pt1500,
    },
    Model {
        name: "youhua-pt1500-h01-2p5g",
        aliases: &["youhua-pt1500-h01-ct-2p5g"],
        image_size: 0x0001_0000,
        requires_env: true,
        requires_static_conf: false,
        requires_device: false,
        extract: extract_youhua_pt1500,
    },
    Model {
        name: "youhua-pt1570-h10-cu-2p5g",
        aliases: &[],
        image_size: 0x0001_0000,
        requires_env: false,
        requires_static_conf: false,
        requires_device: true,
        extract: extract_youhua_pt1570_cu,
    },
    Model {
        name: "youhua-pt1570-h10-ct-2p5g",
        aliases: &[],
        image_size: 0x0001_0000,
        requires_env: true,
        requires_static_conf: true,
        requires_device: false,
        extract: extract_youhua_pt1570_h10_ct_2p5g,
    },
    Model {
        name: "youhua-pt1570-r10-4ge",
        aliases: &["youhua-pt1570-r10-cu-4ge"],
        image_size: 0x0001_0000,
        requires_env: false,
        requires_static_conf: false,
        requires_device: true,
        extract: extract_youhua_pt1570_cu,
    },
];

pub fn model(name: &str) -> Result<&'static Model, String> {
    MODELS
        .iter()
        .find(|m| m.name == name || m.aliases.contains(&name))
        .ok_or_else(|| format!("unknown model: {name}"))
}

fn is_zero_ciphertext(text: &str) -> bool {
    let mut saw_digit = false;
    for token in text
        .split(|c: char| matches!(c, ',' | ':' | '-' | ' ' | '\t' | '\r' | '\n'))
        .filter(|part| !part.is_empty())
    {
        let hex = token
            .strip_prefix("0x")
            .or_else(|| token.strip_prefix("0X"))
            .unwrap_or(token);
        if hex.is_empty() || !hex.bytes().all(|b| b == b'0') {
            return false;
        }
        saw_digit = true;
    }
    saw_digit
}

fn extract_tianyi_tyfza1_common(config: &realtek::ConfigFiles) -> Result<Vec<Section>, String> {
    let mut sections = realtek::extract_wifi_sections(config)?;
    for (file, name) in [
        ("rtkbosa_k.bin", "BOSA_CALIBRATION"),
        ("rtkoltbosa_k.bin", "BOSA_OLT_CALIBRATION"),
    ] {
        if let Some(data) = config.files.get(file) {
            sections.push(Section {
                name,
                data: data.clone(),
            });
        }
    }
    Ok(sections)
}

fn extract_tianyi_tyfza1_fpga(input: &Input<'_>) -> Result<Vec<Section>, String> {
    let device = input.device()?;
    let config = realtek::load_config(device)?;
    let mut sections = extract_tianyi_tyfza1_common(&config)?;
    if let Some(ciphertext) = optional_field(&config.hs, "HW_OLTFPGA_CIPHERTEXT")
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty() && !is_zero_ciphertext(v))
    {
        sections.push(section_string("FPGA_CIPHERTEXT", &ciphertext)?);
    }
    if let Some(fpga) = device.volumes.get("ubi_fpga") {
        sections.push(Section {
            name: "FPGA_IMAGE",
            data: fpga.lebs.concat(),
        });
    }
    Ok(sections)
}

/// V1.0.5+ TYFZA1 ASIC boards replace the SPI-loaded Pango/Xilinx FPGA with a
/// hardwired UMM1001M OLT ASIC (MDIO-only `cane-fpga` binding only
/// `bosa_olt_calibration`). Both 2.5G and 4GE ASIC variants share the unified
/// 8 MiB `tianyi-tyfza1` U-Boot factory volume and OpenWrt DTS `nvmem-layout`,
/// while leaving `FPGA_CIPHERTEXT` and `FPGA_IMAGE` erased (`0xFF`).
fn extract_tianyi_tyfza1_asic(input: &Input<'_>) -> Result<Vec<Section>, String> {
    let device = input.device()?;
    let config = realtek::load_config(device)?;
    extract_tianyi_tyfza1_common(&config)
}

/// TYFCA1 (FTTR slave) carries the same identity and calibration material as
/// TYFZA1, all of it in ubi_Config. What it does not carry is anything FPGA
/// related: the stock ubi_device has ten volumes and none of them is ubi_fpga,
/// and ubi_Config holds only rtkbosa_k.bin (1024 B) with no rtkoltbosa_k.bin.
/// HW_OLTFPGA_CIPHERTEXT does exist, but it reads as eight zero words, so no key
/// is provisioned and storing that string would only produce noise. The three
/// FPGA/OLT sections are therefore omitted, which is also what keeps the image
/// at 64 KiB - FPGA_IMAGE starts at 0x10000 and would not fit anyway.
///
/// config_hs.xml carries the only per-unit material on this box, and it is real
/// Wi-Fi calibration: two sets of TSSI tables (HW_XCAP_WLAN0_AX = 65,
/// HW_XCAP_WLAN1_AX = 63) plus two WLAN MACs derived from ELAN_MAC_ADDR
/// (base+2 in RADIO0, base+1 in RADIO1). WIFI_SUPPORT=0 and RFE_TYPE=255 do not
/// contradict that - they only mean the stock firmware never brought the radios
/// up. The board itself has two PCIe WiFi 6 chips (RTL8832C and RTL8192X), so
/// extract_wifi_sections is used unchanged: dropping it would discard the only
/// calibration on the box.
fn extract_tianyi_tyfca1_2p5g(input: &Input<'_>) -> Result<Vec<Section>, String> {
    let device = input.device()?;
    let config = realtek::load_config(device)?;
    realtek::warn_backup_in_config(&config, realtek::HS_BACKUP_FILE);
    let mut sections = realtek::extract_wifi_sections(&config)?;
    if let Some(data) = config.files.get("rtkbosa_k.bin") {
        sections.push(Section {
            name: "BOSA_CALIBRATION",
            data: data.clone(),
        });
    }
    Ok(sections)
}

fn extract_youhua_pt1500(input: &Input<'_>) -> Result<Vec<Section>, String> {
    keyparam::extract(input.env()?)
}

/// Youhua PT1570 Unicom variants (PT1570-H10-CU 2.5G and PT1570-R10 4GE) store
/// hardware identity and dual-band Wi-Fi calibration in `ubi_Config/config_hs.xml`
/// and `config.xml`. Provisioned units may update `config_hs.xml` while leaving
/// `config_hs_bak.xml` at the factory template, so backup mismatches warn rather
/// than abort. Both OpenWrt DTS files also expose `bosa-calibration@4000`, so
/// `rtkbosa_k.bin` is preserved when present (EEPROM-backed units omit it).
fn extract_youhua_pt1570_cu(input: &Input<'_>) -> Result<Vec<Section>, String> {
    let device = input.device()?;
    let config = realtek::load_config(device)?;
    realtek::warn_backup_in_config(&config, realtek::HS_BACKUP_FILE);
    realtek::warn_backup_in_volume(device, "ubi_apps", realtek::HS_BACKUP_FILE, &config.hs);
    let mut sections = realtek::extract_wifi_sections(&config)?;
    if let Some(data) = config.files.get("rtkbosa_k.bin") {
        sections.push(Section {
            name: "BOSA_CALIBRATION",
            data: data.clone(),
        });
    }
    Ok(sections)
}

/// Youhua PT1570-H10-CT 2.5G shares the same 64 KiB Factory layout fields as
/// PT1570-H10-CU (identity at `0x1000..0x10e0`, dual-band `TYFC0003` Wi-Fi
/// calibration at `0x2000`/`0x3000`, optional BOSA slot at `0x4000`), but reads
/// its stock data from U-Boot `env`/`env2` (`kp_*`) and `mtd3(static_conf)`
/// (`/** NV_CFG **/`).
fn extract_youhua_pt1570_h10_ct_2p5g(input: &Input<'_>) -> Result<Vec<Section>, String> {
    let (base_mac, mut sections) = keyparam::extract_with_base_mac(input.env()?)?;
    sections.extend(nvcfg::extract_wifi_sections(input.static_conf()?, base_mac)?);
    Ok(sections)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_canonical_models_and_aliases() {
        assert_eq!(model("tianyi-tyfza1-2p5g").unwrap().name, "tianyi-tyfza1-2p5g");
        assert_eq!(model("tianyi-tyfza1-4ge").unwrap().name, "tianyi-tyfza1-4ge");
        assert_eq!(
            model("tianyi-tyfza1-2p5g-asic").unwrap().name,
            "tianyi-tyfza1-2p5g-asic"
        );
        assert_eq!(
            model("tianyi-tyfza1-4ge-asic").unwrap().name,
            "tianyi-tyfza1-4ge-asic"
        );
        assert_eq!(model("tianyi-tyfca1-2p5g").unwrap().name, "tianyi-tyfca1-2p5g");
        assert_eq!(
            model("youhua-pt1500-h10-2p5g").unwrap().name,
            "youhua-pt1500-h10-ct-2p5g"
        );
        assert_eq!(
            model("youhua-pt1500-h01-ct-2p5g").unwrap().name,
            "youhua-pt1500-h01-2p5g"
        );
        assert_eq!(
            model("youhua-pt1570-h10-cu-2p5g").unwrap().name,
            "youhua-pt1570-h10-cu-2p5g"
        );
        assert_eq!(
            model("youhua-pt1570-h10-ct-2p5g").unwrap().name,
            "youhua-pt1570-h10-ct-2p5g"
        );
        assert_eq!(
            model("youhua-pt1570-r10-cu-4ge").unwrap().name,
            "youhua-pt1570-r10-4ge"
        );
        assert!(model("unknown-board").is_err());
    }

    #[test]
    fn detects_all_zero_fpga_ciphertext() {
        assert!(is_zero_ciphertext(
            "00000000,00000000,00000000,00000000,00000000,00000000,00000000,00000000"
        ));
        assert!(is_zero_ciphertext("0x00000000,0x0"));
        assert!(!is_zero_ciphertext(
            "e16095c3,147348da,c89b24a4,02b6cc8e,7433e693,da89a64a,dc5c845b,54356b36"
        ));
        assert!(!is_zero_ciphertext(""));
    }

    #[test]
    fn builds_pt1570_h10_ct_with_same_fields_as_cu() {
        use crate::layout;
        use std::collections::BTreeMap;

        let env = EnvSet {
            variables: BTreeMap::from([
                ("kp_ucaBaseMacAddr".into(), "fc:34:e2:d0:4c:2c".into()),
                ("kp_ulNumMacAddrs".into(), "11".into()),
                ("kp_szXponSN".into(), "YHTCE2D04C2C".into()),
                ("kp_szSerialNumber".into(), "38861FC34E2D04C2C".into()),
                ("kp_szProductClass".into(), "PT1570-H10".into()),
                ("kp_szHwVersion".into(), "PT1570R_V01".into()),
                ("sw_active".into(), "1".into()),
                ("sw_version0".into(), "V4.0.0".into()),
                ("sw_version1".into(), "V6.05.1001".into()),
            ]),
        };
        let static_conf = EnvSet {
            variables: BTreeMap::from([
                ("HW_WLAN0_FEM_TYPE".into(), "17".into()),
                ("HW_WLAN1_FEM_TYPE".into(), "238".into()),
                ("HW_THERMAL_A_WLAN0".into(), "27".into()),
                ("HW_THERMAL_B_WLAN0".into(), "27".into()),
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
        };
        let m = model("youhua-pt1570-h10-ct-2p5g").unwrap();
        let sections = (m.extract)(&Input {
            env: Some(&env),
            static_conf: Some(&static_conf),
            device: None,
        })
        .unwrap();
        let bin = layout::build(m.image_size, &sections).unwrap();
        assert_eq!(bin.len(), 0x10000);
        assert_eq!(&bin[0x1000..0x1006], &[0xfc, 0x34, 0xe2, 0xd0, 0x4c, 0x2c]);
        assert_eq!(&bin[0x1050..0x1055], b"YHTC\0");
        assert_eq!(&bin[0x1060..0x1065], b"1570\0");
        assert_eq!(&bin[0x1070..0x107b], b"PT1570-H10\0");
        assert_eq!(&bin[0x10b0..0x10ba], b"V6.05.1001");
        assert_eq!(&bin[0x2000..0x2008], b"TYFC0003");
        assert_eq!(&bin[0x200d..0x2010], &[39, 38, 91]);
        assert_eq!(&bin[0x2042..0x2048], &[0xfc, 0x34, 0xe2, 0xd0, 0x4c, 0x2e]);
        assert_eq!(&bin[0x3000..0x3008], b"TYFC0003");
        assert_eq!(&bin[0x300d..0x3010], &[27, 27, 64]);
        assert_eq!(&bin[0x3042..0x3048], &[0xfc, 0x34, 0xe2, 0xd0, 0x4c, 0x2d]);
        assert!(bin[0x4000..0x4400].iter().all(|&b| b == 0xff));
    }
}
