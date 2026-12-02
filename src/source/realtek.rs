use crate::calib::{flash_calibration, RADIO0_5G, RADIO1_2G};
use crate::layout::{section_mac, section_mac_count, section_string, Section};
use crate::mac;
use crate::ubi::Image as UbiImage;
use crate::ubifs::{self, Files};
use crate::xml::{chain_field, field, optional_field, require_wrapped};

pub const CONFIG_VOLUME: &str = "ubi_Config";
pub const HS_CONFIG_FILE: &str = "config_hs.xml";
pub const HS_BACKUP_FILE: &str = "config_hs_bak.xml";
pub const CURRENT_CONFIG_FILE: &str = "config.xml";

pub struct ConfigFiles {
    pub files: Files,
    pub hs: String,
    pub cs: String,
}

pub fn load_config(device: &UbiImage) -> Result<ConfigFiles, String> {
    let files = ubifs::extract(&device.volume(CONFIG_VOLUME)?.lebs)?;
    let hs = read_text(&files, HS_CONFIG_FILE)?.to_string();
    let cs = read_text(&files, CURRENT_CONFIG_FILE)?.to_string();
    require_wrapped(
        &hs,
        "<Config_Information_File_HS>",
        "</Config_Information_File_HS>",
        HS_CONFIG_FILE,
    )?;
    require_wrapped(
        &cs,
        "<Config_Information_File_8671>",
        "</Config_Information_File_8671>",
        CURRENT_CONFIG_FILE,
    )?;
    Ok(ConfigFiles { files, hs, cs })
}

pub fn verify_backup_in_config(config: &ConfigFiles, name: &str) -> Result<(), String> {
    if config
        .files
        .get(name)
        .is_some_and(|copy| copy != config.hs.as_bytes())
    {
        return Err(format!("hardware configuration copy {name} in {CONFIG_VOLUME} disagrees"));
    }
    Ok(())
}

pub fn verify_backup_in_volume(
    device: &UbiImage,
    volume_name: &str,
    file_name: &str,
    hs: &str,
) -> Result<(), String> {
    if let Some(volume) = device.volumes.get(volume_name) {
        match ubifs::extract_root_file(&volume.lebs, file_name) {
            Ok(Some(copy)) if copy != hs.as_bytes() => {
                return Err(format!(
                    "hardware configuration copy {file_name} in {volume_name} disagrees"
                ));
            }
            Ok(_) => {}
            Err(error) => eprintln!("warning: cannot read {file_name} in {volume_name}: {error}"),
        }
    }
    Ok(())
}

pub fn extract_wifi_sections(config: &ConfigFiles) -> Result<Vec<Section>, String> {
    let base_mac = mac::parse(&field(&config.hs, "ELAN_MAC_ADDR")?)?;
    mac::validate_unicast(base_mac)?;
    let epon_mac = match chain_field(&config.cs, "EPON_LLID_TBL", "macAddr") {
        Some(value) => {
            let parsed = mac::parse(&value)?;
            mac::validate_unicast(parsed)?;
            parsed
        }
        None => base_mac,
    };
    let mut out = vec![
        section_mac_count("BASE_MAC", base_mac, 3),
        section_mac("EPON_MAC", epon_mac),
    ];
    if let Some(pon_sn) = optional_field(&config.hs, "GPON_SN").filter(|v| !v.is_empty()) {
        out.push(section_string("PON_SN", &pon_sn)?);
    }
    out.push(Section {
        name: "WIFI_CAL_RADIO0",
        data: flash_calibration(&config.hs, &RADIO0_5G, base_mac)?,
    });
    out.push(Section {
        name: "WIFI_CAL_RADIO1",
        data: flash_calibration(&config.hs, &RADIO1_2G, base_mac)?,
    });
    Ok(out)
}

fn read_text<'a>(files: &'a Files, name: &str) -> Result<&'a str, String> {
    let data = files
        .get(name)
        .ok_or_else(|| format!("{name} is missing from {CONFIG_VOLUME}"))?;
    std::str::from_utf8(data).map_err(|_| format!("{name} is not valid UTF-8"))
}
