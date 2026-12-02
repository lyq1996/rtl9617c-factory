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
