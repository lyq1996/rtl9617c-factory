use crate::mac;

#[derive(Clone, Copy)]
pub enum FieldKind {
    MacCount,
    Mac,
    Ascii,
    Bytes,
}

pub struct Field {
    pub name: &'static str,
    pub offset: u32,
    pub capacity: u32,
    pub kind: FieldKind,
}

pub const FIELDS: &[Field] = &[
    Field { name: "BASE_MAC", offset: 0x1000, capacity: 0x10, kind: FieldKind::MacCount },
    Field { name: "EPON_MAC", offset: 0x1010, capacity: 0x06, kind: FieldKind::Mac },
    Field { name: "PON_SN", offset: 0x1020, capacity: 0x10, kind: FieldKind::Ascii },
    Field { name: "DEVICE_SN", offset: 0x1030, capacity: 0x20, kind: FieldKind::Ascii },
    Field { name: "PON_VENDOR_ID", offset: 0x1050, capacity: 0x10, kind: FieldKind::Ascii },
    Field { name: "OAM_MODEL", offset: 0x1060, capacity: 0x10, kind: FieldKind::Ascii },
    Field { name: "EQUIPMENT_ID", offset: 0x1070, capacity: 0x20, kind: FieldKind::Ascii },
    Field { name: "HARDWARE_VERSION", offset: 0x1090, capacity: 0x20, kind: FieldKind::Ascii },
    Field { name: "SOFTWARE_VERSION", offset: 0x10B0, capacity: 0x20, kind: FieldKind::Ascii },
    Field { name: "OMCC_VERSION", offset: 0x10D0, capacity: 0x10, kind: FieldKind::Ascii },
    Field { name: "WIFI_CAL_RADIO0", offset: 0x2000, capacity: 0x1000, kind: FieldKind::Bytes },
    Field { name: "WIFI_CAL_RADIO1", offset: 0x3000, capacity: 0x1000, kind: FieldKind::Bytes },
    Field { name: "BOSA_CALIBRATION", offset: 0x4000, capacity: 0x0400, kind: FieldKind::Bytes },
    Field { name: "BOSA_OLT_CALIBRATION", offset: 0x4800, capacity: 0x0400, kind: FieldKind::Bytes },
    Field { name: "FPGA_CIPHERTEXT", offset: 0x4C00, capacity: 0x0080, kind: FieldKind::Ascii },
    Field { name: "FPGA_IMAGE", offset: 0x10000, capacity: 0x7E0000, kind: FieldKind::Bytes },
];

pub fn field(name: &str) -> Result<&'static Field, String> {
    FIELDS
        .iter()
        .find(|f| f.name == name)
        .ok_or_else(|| format!("unknown factory field {name}"))
}

pub fn encode_string(value: &str, capacity: usize) -> Result<Vec<u8>, String> {
    let mut out = value.as_bytes().to_vec();
    out.push(0);
    if out.len() > capacity {
        return Err(format!(
            "string field does not fit: {} bytes > {} capacity",
            out.len(),
            capacity
        ));
    }
    Ok(out)
}

pub struct Section {
    pub name: &'static str,
    pub data: Vec<u8>,
}

pub fn section_mac(name: &'static str, address: [u8; 6]) -> Section {
    Section {
        name,
        data: address.to_vec(),
    }
}

pub fn section_mac_count(name: &'static str, address: [u8; 6], count: u32) -> Section {
    let mut data = address.to_vec();
    data.extend_from_slice(&count.to_le_bytes());
    Section { name, data }
}

pub fn section_string(name: &'static str, value: &str) -> Result<Section, String> {
    let spec = field(name)?;
    Ok(Section {
        name,
        data: encode_string(value, spec.capacity as usize)?,
    })
}

pub fn format_section(section: &Section) -> Result<String, String> {
    let spec = field(section.name)?;
    Ok(match spec.kind {
        FieldKind::MacCount => {
            if section.data.len() != 10 {
                format!("{} bytes", section.data.len())
            } else {
                let address: [u8; 6] = section.data[0..6].try_into().unwrap();
                let count = u32::from_le_bytes(section.data[6..10].try_into().unwrap());
                format!("{} (count={count})", mac::format(address))
            }
        }
        FieldKind::Mac => {
            if section.data.len() != 6 {
                format!("{} bytes", section.data.len())
            } else {
                let address: [u8; 6] = section.data[0..6].try_into().unwrap();
                mac::format(address)
            }
        }
        FieldKind::Ascii => {
            let trimmed = section.data.strip_suffix(&[0]).unwrap_or(&section.data);
            String::from_utf8_lossy(trimmed).into_owned()
        }
        FieldKind::Bytes => format!("{} bytes", section.data.len()),
    })
}

pub fn build(image_size: usize, sections: &[Section]) -> Result<Vec<u8>, String> {
    let mut image = vec![0xffu8; image_size];
    let mut written: Vec<&'static str> = Vec::new();
    for section in sections {
        let spec = field(section.name)?;
        if written.contains(&spec.name) {
            return Err(format!("duplicate section {}", spec.name));
        }
        if section.data.len() > spec.capacity as usize {
            return Err(format!(
                "section {} exceeds capacity: {} > {}",
                spec.name,
                section.data.len(),
                spec.capacity
            ));
        }
        let offset = spec.offset as usize;
        let end = offset + section.data.len();
        if end > image_size {
            return Err(format!(
                "section {} exceeds image size: 0x{end:x} > 0x{image_size:x}",
                spec.name
            ));
        }
        image[offset..end].copy_from_slice(&section.data);
        written.push(spec.name);
    }
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_sections_at_fixed_offsets() {
        let image = build(
            0x2000,
            &[
                Section { name: "EPON_MAC", data: vec![1, 2, 3, 4, 5, 6] },
                Section { name: "PON_SN", data: b"TYZDD0046AB9\0".to_vec() },
            ],
        )
        .unwrap();
        assert_eq!(image.len(), 0x2000);
        assert_eq!(image[0x1010..0x1010 + 6], [1, 2, 3, 4, 5, 6]);
        assert_eq!(&image[0x1020..0x1020 + 13], b"TYZDD0046AB9\0");
        assert_eq!(image[0x102D], 0xff);
        assert_eq!(image[0], 0xff);
    }

    #[test]
    fn rejects_oversize() {
        assert!(build(
            0x2000,
            &[Section { name: "PON_SN", data: vec![0x41; 32] }]
        )
        .is_err());
    }

    #[test]
    fn rejects_section_past_image_size() {
        assert!(build(
            0x1000,
            &[Section { name: "BASE_MAC", data: vec![0x41; 16] }]
        )
        .is_err());
    }

    #[test]
    fn places_fpga_ciphertext_at_0x4c00() {
        let key = "01020304,05060708,090a0b0c,0d0e0f10,11121314,15161718,191a1b1c,1d1e1f20";
        let section = section_string("FPGA_CIPHERTEXT", key).unwrap();
        let image = build(0x5000, &[section]).unwrap();
        assert_eq!(&image[0x4C00..0x4C00 + key.len()], key.as_bytes());
        assert_eq!(image[0x4C00 + key.len()], 0);
        assert_eq!(image[0x4C00 + key.len() + 1], 0xff);
    }

    #[test]
    fn formats_sections() {
        let mac_cnt = section_mac_count("BASE_MAC", [0xd0, 0x5b, 0xcb, 0x9c, 0x9b, 0xf0], 3);
        assert_eq!(format_section(&mac_cnt).unwrap(), "d0:5b:cb:9c:9b:f0 (count=3)");
        let sn = section_string("PON_SN", "TYZDD0046AB9").unwrap();
        assert_eq!(format_section(&sn).unwrap(), "TYZDD0046AB9");
    }

    #[test]
    fn places_pon_identity_fields_at_0x1050() {
        let sections = vec![
            section_string("PON_VENDOR_ID", "TYZD").unwrap(),
            section_string("OAM_MODEL", "FZA1").unwrap(),
            section_string("EQUIPMENT_ID", "TYFZA1").unwrap(),
            section_string("HARDWARE_VERSION", "V1.0.0").unwrap(),
            section_string("SOFTWARE_VERSION", "V1.0.4").unwrap(),
            section_string("OMCC_VERSION", "0x80").unwrap(),
        ];
        let image = build(0x2000, &sections).unwrap();
        assert_eq!(&image[0x1050..0x1055], b"TYZD\0");
        assert_eq!(image[0x1055], 0xff);
        assert_eq!(&image[0x1060..0x1065], b"FZA1\0");
        assert_eq!(&image[0x1070..0x1077], b"TYFZA1\0");
        assert_eq!(&image[0x1090..0x1097], b"V1.0.0\0");
        assert_eq!(&image[0x10B0..0x10B7], b"V1.0.4\0");
        assert_eq!(&image[0x10D0..0x10D5], b"0x80\0");
    }

    #[test]
    fn rejects_unknown_field() {
        assert!(build(
            0x2000,
            &[Section { name: "UNKNOWN", data: vec![0x41; 4] }]
        )
        .is_err());
    }

    #[test]
    fn enforces_bosa_calibration_dts_capacity() {
        assert!(build(
            0x5000,
            &[Section { name: "BOSA_CALIBRATION", data: vec![0x55; 0x400] }]
        )
        .is_ok());
        assert!(build(
            0x5000,
            &[Section { name: "BOSA_CALIBRATION", data: vec![0x55; 0x401] }]
        )
        .is_err());
    }
}
