use crate::crc::zlib;
use std::collections::BTreeMap;

pub struct EnvSet {
    pub variables: BTreeMap<String, String>,
}

impl EnvSet {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.variables.get(key).map(|v| v.as_str())
    }
}

/// Compare U-Boot redundant environment 8-bit serial flags with wraparound
/// handling (`255 -> 0` wraps around to newer).
fn flags_newer(candidate: u8, current: u8) -> bool {
    (candidate.wrapping_sub(current) as i8) > 0
}

pub fn load(partitions: &[&[u8]]) -> Result<EnvSet, String> {
    let mut best: Option<(u8, usize, BTreeMap<String, String>)> = None;
    for (index, partition) in partitions.iter().enumerate() {
        if let Some((flags, variables)) = parse(partition) {
            if best.as_ref().map_or(true, |(f, ..)| flags_newer(flags, *f)) {
                best = Some((flags, index, variables));
            }
        }
    }
    match best {
        Some((_, _, variables)) => Ok(EnvSet { variables }),
        None => Err("no valid U-Boot environment partition".into()),
    }
}

pub fn load_static_conf(data: &[u8]) -> Result<EnvSet, String> {
    if let Some((_, variables)) = parse(data) {
        return Ok(EnvSet { variables });
    }
    if let Some(variables) = parse_non_redundant(data) {
        return Ok(EnvSet { variables });
    }
    Err("no valid static_conf (NV_CFG) partition".into())
}

fn parse_entries(body: &[u8]) -> Option<BTreeMap<String, String>> {
    let mut map = BTreeMap::new();
    for entry in body.split(|&b| b == 0) {
        if entry.is_empty() {
            break;
        }
        let Ok(text) = std::str::from_utf8(entry) else {
            continue;
        };
        let Some((key, value)) = text.split_once('=') else {
            continue;
        };
        map.insert(key.to_string(), value.to_string());
    }
    if map.is_empty() {
        return None;
    }
    Some(map)
}

fn parse(data: &[u8]) -> Option<(u8, BTreeMap<String, String>)> {
    if data.len() < 8 || data[0..4] == [0xff; 4] {
        return None;
    }
    let stored = u32::from_le_bytes(data[0..4].try_into().ok()?);
    let body = &data[5..];
    if zlib(body) != stored {
        return None;
    }
    let map = parse_entries(body)?;
    Some((data[4], map))
}

fn parse_non_redundant(data: &[u8]) -> Option<BTreeMap<String, String>> {
    if data.len() < 8 || data[0..4] == [0xff; 4] {
        return None;
    }
    let stored = u32::from_le_bytes(data[0..4].try_into().ok()?);
    let body = &data[4..];
    if zlib(body) != stored {
        return None;
    }
    parse_entries(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_raw(flags: u8, mut body: Vec<u8>) -> Vec<u8> {
        body.push(0);
        body.resize(64, 0xff);
        let mut out = zlib(&body).to_le_bytes().to_vec();
        out.push(flags);
        out.extend_from_slice(&body);
        out
    }

    fn encode_env(flags: u8, vars: &[(&str, &str)]) -> Vec<u8> {
        let mut body = Vec::new();
        for (k, v) in vars {
            body.extend_from_slice(k.as_bytes());
            body.push(b'=');
            body.extend_from_slice(v.as_bytes());
            body.push(0);
        }
        encode_raw(flags, body)
    }

    #[test]
    fn selects_highest_valid_flags() {
        let low = encode_env(1, &[("k", "old")]);
        let high = encode_env(5, &[("k", "new")]);
        let mut corrupt = encode_env(99, &[("k", "bad")]);
        corrupt[0] ^= 0xff;
        let set = load(&[&low, &high, &corrupt]).unwrap();
        assert_eq!(set.get("k"), Some("new"));
    }

    #[test]
    fn skips_malformed_entries() {
        let raw = encode_raw(1, b"/* FLASh_LAYOUT */\0k=v\0\xff\xfe\0".to_vec());
        let set = load(&[&raw]).unwrap();
        assert_eq!(set.get("k"), Some("v"));
    }

    #[test]
    fn rejects_invalid_partitions() {
        assert!(load(&[&[0xff; 64]]).is_err());
    }

    #[test]
    fn stops_parsing_at_double_nul_terminator() {
        let mut body = Vec::new();
        body.extend_from_slice(b"ethaddr=00:11:22:33:44:55\0\0stale=junk\0ethaddr=ff:ff:ff:ff:ff:ff\0");
        body.resize(96, 0);
        let mut raw = zlib(&body).to_le_bytes().to_vec();
        raw.push(1);
        raw.extend_from_slice(&body);
        let set = load(&[&raw]).unwrap();
        assert_eq!(set.get("ethaddr"), Some("00:11:22:33:44:55"));
        assert_eq!(set.get("stale"), None);
    }

    #[test]
    fn handles_8bit_flags_wraparound_255_to_0() {
        let old = encode_env(255, &[("k", "old_255")]);
        let wrapped = encode_env(0, &[("k", "new_0")]);
        assert_eq!(load(&[&old, &wrapped]).unwrap().get("k"), Some("new_0"));
        assert_eq!(load(&[&wrapped, &old]).unwrap().get("k"), Some("new_0"));
    }

    #[test]
    fn loads_nvcfg_static_conf_redundant_and_non_redundant() {
        let redundant = encode_raw(
            0x13,
            b"/** NV_CFG **/\n\0HW_WLAN0_FEM_TYPE=17\0HW_XCAP_WLAN1_AX=91\0".to_vec(),
        );
        let set = load_static_conf(&redundant).unwrap();
        assert_eq!(set.get("HW_WLAN0_FEM_TYPE"), Some("17"));
        assert_eq!(set.get("HW_XCAP_WLAN1_AX"), Some("91"));

        let mut body = b"/** NV_CFG **/\n\0HW_XCAP_WLAN0_AX=64\0\0".to_vec();
        body.resize(64, 0xff);
        let mut non_redundant = zlib(&body).to_le_bytes().to_vec();
        non_redundant.extend_from_slice(&body);
        let set2 = load_static_conf(&non_redundant).unwrap();
        assert_eq!(set2.get("HW_XCAP_WLAN0_AX"), Some("64"));

        assert!(load_static_conf(&[0xff; 64]).is_err());
    }
}
