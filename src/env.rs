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

pub fn load(partitions: &[&[u8]]) -> Result<EnvSet, String> {
    let mut best: Option<(u8, usize, BTreeMap<String, String>)> = None;
    for (index, partition) in partitions.iter().enumerate() {
        if let Some((flags, variables)) = parse(partition) {
            if best.as_ref().map_or(true, |(f, ..)| flags > *f) {
                best = Some((flags, index, variables));
            }
        }
    }
    match best {
        Some((_, _, variables)) => Ok(EnvSet { variables }),
        None => Err("no valid U-Boot environment partition".into()),
    }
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
    Some((data[4], map))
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
}
