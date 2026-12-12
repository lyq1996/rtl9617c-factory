use crate::crc::register;
use std::collections::BTreeMap;

const SEED: u32 = 0xFFFF_FFFF;
const VTBL_VOL_ID: u32 = 0x7FFF_EFFF;
const VTBL_RECORD_SIZE: usize = 172;
const MAX_VOLUMES: usize = 128;

pub struct Volume {
    pub lebs: Vec<Vec<u8>>,
}

pub struct Image {
    pub peb_size: usize,
    pub leb_size: usize,
    pub volumes: BTreeMap<String, Volume>,
}

impl Image {
    pub fn volume(&self, name: &str) -> Result<&Volume, String> {
        self.volumes
            .get(name)
            .ok_or_else(|| format!("UBI volume {name} is missing"))
    }
}

fn be32(d: &[u8], offset: usize) -> Result<u32, String> {
    let end = offset.checked_add(4).ok_or("UBI header offset overflow")?;
    let raw = d
        .get(offset..end)
        .ok_or("image truncated in UBI header")?;
    Ok(u32::from_be_bytes(raw.try_into().unwrap()))
}

fn be64(d: &[u8], offset: usize) -> Result<u64, String> {
    let end = offset.checked_add(8).ok_or("UBI header offset overflow")?;
    let raw = d
        .get(offset..end)
        .ok_or("image truncated in UBI header")?;
    Ok(u64::from_be_bytes(raw.try_into().unwrap()))
}

fn check_crc(d: &[u8], expected: u32) -> Result<(), String> {
    let actual = register(d, SEED);
    if actual != expected {
        return Err(format!(
            "UBI CRC mismatch: stored 0x{expected:08x}, calculated 0x{actual:08x}"
        ));
    }
    Ok(())
}

pub fn parse(image: &[u8]) -> Result<Image, String> {
    let peb_size = (16..=20)
        .map(|n| 1usize << n)
        .find(|&s| image.len() % s == 0 && image.get(s..s + 4) == Some(b"UBI#"))
        .ok_or("cannot determine UBI erase block size")?;
    let mut blocks: BTreeMap<(u32, u32), (u64, Vec<u8>)> = BTreeMap::new();
    let mut leb_size = 0usize;
    for chunk in image.chunks_exact(peb_size) {
        if chunk.iter().all(|&b| b == 0xff) {
            continue;
        }
        if !chunk.starts_with(b"UBI#") {
            return Err("invalid UBI erase counter header".into());
        }
        check_crc(&chunk[..60], be32(chunk, 60)?)?;
        let vid_offset = be32(chunk, 16)? as usize;
        let data_offset = be32(chunk, 20)? as usize;
        let vid_end = vid_offset
            .checked_add(64)
            .ok_or("UBI header offsets out of range")?;
        if vid_offset >= peb_size || data_offset > peb_size || vid_end > peb_size {
            return Err("UBI header offsets out of range".into());
        }
        let vid = &chunk[vid_offset..vid_end];
        if vid.iter().all(|&b| b == 0xff) {
            continue;
        }
        if !vid.starts_with(b"UBI!") {
            return Err("invalid UBI VID header".into());
        }
        check_crc(&vid[..60], be32(vid, 60)?)?;
        let vol_id = be32(vid, 8)?;
        let lnum = be32(vid, 12)?;
        let data_size = be32(vid, 20)? as usize;
        let payload = chunk[data_offset..].to_vec();
        if leb_size == 0 {
            leb_size = payload.len();
        }
        if vid[6] != 0 || vid[5] == 2 {
            let size = data_size.min(payload.len());
            let validity = check_crc(&payload[..size], be32(vid, 32)?);
            if validity.is_err() && vid[6] != 0 {
                continue;
            }
            validity?;
        }
        let sequence = be64(vid, 40)?;
        match blocks.get(&(vol_id, lnum)) {
            Some((old, _)) if *old > sequence => {}
            _ => {
                blocks.insert((vol_id, lnum), (sequence, payload));
            }
        }
    }
    if leb_size == 0 {
        return Err("UBI image contains no data blocks".into());
    }
    let table = blocks
        .get(&(VTBL_VOL_ID, 0))
        .or_else(|| blocks.get(&(VTBL_VOL_ID, 1)))
        .ok_or("UBI volume table is missing")?
        .1
        .clone();
    let peb_count = image.len() / peb_size;
    let mut total_reserved = 0usize;
    let mut volumes: BTreeMap<String, Volume> = BTreeMap::new();
    for (index, record) in table.chunks_exact(VTBL_RECORD_SIZE).take(MAX_VOLUMES).enumerate() {
        let reserved = i32::from_be_bytes(record[0..4].try_into().unwrap());
        if reserved == 0 {
            continue;
        }
        if reserved < 0 {
            return Err("invalid UBI volume reserved PEB count".into());
        }
        let name_len = u16::from_be_bytes(record[14..16].try_into().unwrap()) as usize;
        if name_len > 128 {
            return Err("invalid UBI volume name length".into());
        }
        check_crc(&record[..168], be32(record, 168)?)?;
        if record[13] != 0 {
            return Err("UBI volume update marker is set".into());
        }
        let name = std::str::from_utf8(&record[16..16 + name_len])
            .map_err(|_| "invalid UBI volume name".to_string())?
            .to_string();
        let reserved_usize = usize::try_from(reserved)
            .map_err(|_| "invalid UBI volume reserved PEB count".to_string())?;
        let reserved_bytes = reserved_usize
            .checked_mul(leb_size)
            .ok_or("UBI volume allocation size overflow")?;
        if reserved_usize > peb_count || reserved_bytes > image.len() {
            return Err(format!(
                "UBI volume {name} reserved PEBs ({reserved_usize}) exceed image PEBs ({peb_count})"
            ));
        }
        total_reserved = total_reserved
            .checked_add(reserved_usize)
            .ok_or("UBI total reserved PEBs overflow")?;
        if total_reserved > peb_count {
            return Err(format!(
                "UBI total reserved PEBs ({total_reserved}) exceed image PEBs ({peb_count})"
            ));
        }
        let reserved_u32 = u32::try_from(reserved_usize)
            .map_err(|_| "invalid UBI volume reserved PEB count".to_string())?;
        let mut lebs = Vec::with_capacity(reserved_usize);
        for lnum in 0..reserved_u32 {
            match blocks.get(&(index as u32, lnum)) {
                Some((_, payload)) => lebs.push(payload.clone()),
                None => {
                    if record[12] == 1 {
                        lebs.push(vec![0xff; leb_size]);
                    } else {
                        return Err(format!(
                            "static volume {name} is missing LEB {lnum}"
                        ));
                    }
                }
            }
        }
        volumes.insert(
            name.clone(),
            Volume { lebs },
        );
    }
    Ok(Image {
        peb_size,
        leb_size,
        volumes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_garbage() {
        assert!(parse(&[0u8; 4096]).is_err());
        assert!(parse(&[0xff; 1 << 18]).is_err());
    }

    fn make_vtbl_image(records: &[(i32, &str)]) -> Vec<u8> {
        let peb_size = 1usize << 16;
        let vid_offset = 2048usize;
        let data_offset = 4096usize;
        let mut image = vec![0xffu8; peb_size * 2];

        for peb_idx in 0..2 {
            let base = peb_idx * peb_size;
            let ec = &mut image[base..base + 64];
            ec.fill(0);
            ec[0..4].copy_from_slice(b"UBI#");
            ec[4] = 1;
            ec[16..20].copy_from_slice(&(vid_offset as u32).to_be_bytes());
            ec[20..24].copy_from_slice(&(data_offset as u32).to_be_bytes());
            let ec_crc = register(&ec[..60], SEED);
            ec[60..64].copy_from_slice(&ec_crc.to_be_bytes());
        }

        let vid = &mut image[vid_offset..vid_offset + 64];
        vid.fill(0);
        vid[0..4].copy_from_slice(b"UBI!");
        vid[4] = 1;
        vid[5] = 1;
        vid[8..12].copy_from_slice(&VTBL_VOL_ID.to_be_bytes());
        vid[12..16].copy_from_slice(&0u32.to_be_bytes());
        vid[40..48].copy_from_slice(&1u64.to_be_bytes());
        let vid_crc = register(&vid[..60], SEED);
        vid[60..64].copy_from_slice(&vid_crc.to_be_bytes());

        let vtbl = &mut image[data_offset..data_offset + VTBL_RECORD_SIZE * MAX_VOLUMES];
        vtbl.fill(0);
        for (idx, (reserved, name)) in records.iter().enumerate() {
            let rec = &mut vtbl[idx * VTBL_RECORD_SIZE..(idx + 1) * VTBL_RECORD_SIZE];
            rec[0..4].copy_from_slice(&reserved.to_be_bytes());
            rec[12] = 1;
            rec[14..16].copy_from_slice(&(name.len() as u16).to_be_bytes());
            rec[16..16 + name.len()].copy_from_slice(name.as_bytes());
            let rec_crc = register(&rec[..168], SEED);
            rec[168..172].copy_from_slice(&rec_crc.to_be_bytes());
        }

        image
    }

    #[test]
    fn rejects_excessive_and_negative_vtbl_reserved_pebs() {
        assert!(parse(&make_vtbl_image(&[(i32::MAX, "oom")])).is_err());
        assert!(parse(&make_vtbl_image(&[(3, "too_many")])).is_err());
        assert!(parse(&make_vtbl_image(&[(2, "vol0"), (1, "vol1")])).is_err());
        assert!(parse(&make_vtbl_image(&[(-1, "neg")])).is_err());

        let parsed = parse(&make_vtbl_image(&[(2, "ok")])).unwrap();
        assert_eq!(parsed.volume("ok").unwrap().lebs.len(), 2);
    }
}
