use crate::env::EnvSet;
use crate::layout::{section_string, Section};
use crate::source::{keyparam, realtek};
use crate::ubi::Image as UbiImage;
use crate::xml::optional_field;

pub struct Input<'a> {
    pub env: Option<&'a EnvSet>,
    pub device: Option<&'a UbiImage>,
}

impl<'a> Input<'a> {
    fn env(&self) -> Result<&'a EnvSet, String> {
        self.env.ok_or_else(|| "U-Boot environment is required".to_string())
    }

    fn device(&self) -> Result<&'a UbiImage, String> {
        self.device.ok_or_else(|| "UBI device image is required".to_string())
    }
}

pub struct Model {
    pub name: &'static str,
    pub image_size: usize,
    pub requires_env: bool,
    pub requires_device: bool,
    pub extract: fn(&Input<'_>) -> Result<Vec<Section>, String>,
}

pub const MODELS: &[Model] = &[
    Model {
        name: "tianyi-tyfza1-2p5g",
        image_size: 0x0080_0000,
        requires_env: false,
        requires_device: true,
        extract: extract_tianyi_tyfza1_2p5g,
    },
    Model {
        name: "tianyi-tyfca1-2p5g",
        image_size: 0x0001_0000,
        requires_env: false,
        requires_device: true,
        extract: extract_tianyi_tyfca1_2p5g,
    },
    Model {
        name: "youhua-pt1500-h10-ct-2p5g",
        image_size: 0x0001_0000,
        requires_env: true,
        requires_device: false,
        extract: extract_youhua_pt1500_h10_ct_2p5g,
    },
    Model {
        name: "youhua-pt1570-h10-cu-2p5g",
        image_size: 0x0001_0000,
        requires_env: false,
        requires_device: true,
        extract: extract_youhua_pt1570_h10_cu_2p5g,
    },
];

pub fn model(name: &str) -> Result<&'static Model, String> {
    MODELS
        .iter()
        .find(|m| m.name == name)
        .ok_or_else(|| format!("unknown model: {name}"))
}

fn extract_tianyi_tyfza1_2p5g(input: &Input<'_>) -> Result<Vec<Section>, String> {
    let device = input.device()?;
    let config = realtek::load_config(device)?;
    let mut sections = realtek::extract_wifi_sections(&config)?;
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
    if let Some(ciphertext) = optional_field(&config.hs, "HW_OLTFPGA_CIPHERTEXT")
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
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
///
/// config_hs.xml and config_hs_bak.xml are byte-identical in the stock dump and
/// that is asserted before anything is extracted. There is no second copy under
/// ubi_apps (unlike PT1570-H10-CU), so no volume check is made.
fn extract_tianyi_tyfca1_2p5g(input: &Input<'_>) -> Result<Vec<Section>, String> {
    let device = input.device()?;
    let config = realtek::load_config(device)?;
    realtek::verify_backup_in_config(&config, realtek::HS_BACKUP_FILE)?;
    let mut sections = realtek::extract_wifi_sections(&config)?;
    if let Some(data) = config.files.get("rtkbosa_k.bin") {
        sections.push(Section {
            name: "BOSA_CALIBRATION",
            data: data.clone(),
        });
    }
    Ok(sections)
}

fn extract_youhua_pt1500_h10_ct_2p5g(input: &Input<'_>) -> Result<Vec<Section>, String> {
    keyparam::extract(input.env()?)
}

fn extract_youhua_pt1570_h10_cu_2p5g(input: &Input<'_>) -> Result<Vec<Section>, String> {
    let device = input.device()?;
    let config = realtek::load_config(device)?;
    realtek::verify_backup_in_config(&config, realtek::HS_BACKUP_FILE)?;
    realtek::verify_backup_in_volume(device, "ubi_apps", realtek::HS_BACKUP_FILE, &config.hs)?;
    realtek::extract_wifi_sections(&config)
}
