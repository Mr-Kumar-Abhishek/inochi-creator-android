use std::io::{Cursor, Read, Write};

use byteorder::{BigEndian, ReadBytesExt, WriteBytesExt};
use thiserror::Error;

use crate::model::{Puppet, TextureEncoding, TextureSlot};

pub const MAGIC_BYTES: &[u8; 8] = b"TRNSRTS\0";
pub const TEX_SECTION: &[u8; 8] = b"TEX_SECT";
pub const EXT_SECTION: &[u8; 8] = b"EXT_SECT";

#[derive(Debug, Error)]
pub enum FmtError {
    #[error("invalid Inochi2D magic header (expected TRNSRTS\\0)")]
    InvalidMagic,
    #[error("expected TEX_SECT header")]
    MissingTexSection,
    #[error("invalid texture encoding tag: {0}")]
    InvalidTextureEncoding(u8),
    #[error("truncated input: declared length exceeds remaining bytes")]
    TruncatedInput,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("UTF-8 error: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),
}

fn read_checked_vec(cur: &mut Cursor<&[u8]>, len: usize, total_len: usize) -> Result<Vec<u8>, FmtError> {
    let remaining = total_len.saturating_sub(cur.position() as usize);
    if len > remaining {
        return Err(FmtError::TruncatedInput);
    }
    let mut buf = vec![0u8; len];
    cur.read_exact(&mut buf)?;
    Ok(buf)
}

/// Reads an Inochi2D `.inp` or `.inx` binary puppet from `bytes`.
pub fn read_puppet(bytes: &[u8]) -> Result<Puppet, FmtError> {
    let total_len = bytes.len();
    let mut cur = Cursor::new(bytes);

    let mut magic = [0u8; 8];
    cur.read_exact(&mut magic)?;
    if &magic != MAGIC_BYTES {
        return Err(FmtError::InvalidMagic);
    }

    let json_len = cur.read_u32::<BigEndian>()? as usize;
    let json_buf = read_checked_vec(&mut cur, json_len, total_len)?;
    let json_str = String::from_utf8(json_buf)?;
    let mut puppet: Puppet = serde_json::from_str(&json_str)?;

    let mut tex_hdr = [0u8; 8];
    cur.read_exact(&mut tex_hdr)?;
    if &tex_hdr != TEX_SECTION {
        return Err(FmtError::MissingTexSection);
    }

    let slot_count = cur.read_u32::<BigEndian>()? as usize;
    let remaining_after_count = total_len.saturating_sub(cur.position() as usize);
    if slot_count > remaining_after_count / 5 {
        return Err(FmtError::TruncatedInput);
    }
    let mut slots = Vec::with_capacity(slot_count);
    for _ in 0..slot_count {
        let tex_len = cur.read_u32::<BigEndian>()? as usize;
        let enc_byte = cur.read_u8()?;
        let encoding = TextureEncoding::from_u8(enc_byte)
            .ok_or(FmtError::InvalidTextureEncoding(enc_byte))?;
        let data = read_checked_vec(&mut cur, tex_len, total_len)?;
        slots.push(TextureSlot { encoding, data });
    }
    puppet.texture_slots = slots;

    // Optional EXT_SECT
    let remaining = total_len.saturating_sub(cur.position() as usize);
    if remaining >= 8 {
        let mut ext_hdr = [0u8; 8];
        cur.read_exact(&mut ext_hdr)?;
        if &ext_hdr == EXT_SECTION {
            let ext_count = cur.read_u32::<BigEndian>()? as usize;
            let rem_ext = total_len.saturating_sub(cur.position() as usize);
            if ext_count > rem_ext / 8 {
                return Err(FmtError::TruncatedInput);
            }
            let mut ext_data = Vec::with_capacity(ext_count);
            for _ in 0..ext_count {
                let name_len = cur.read_u32::<BigEndian>()? as usize;
                let name_buf = read_checked_vec(&mut cur, name_len, total_len)?;
                let name = String::from_utf8(name_buf)?;

                let data_len = cur.read_u32::<BigEndian>()? as usize;
                let data = read_checked_vec(&mut cur, data_len, total_len)?;
                ext_data.push((name, data));
            }
            puppet.ext_data = ext_data;
        }
    }

    // Initialize parameter runtime values to defaults.
    for p in &mut puppet.param {
        p.value = p.defaults;
    }

    Ok(puppet)
}

/// Serializes a `Puppet` into an Inochi2D `.inp`/`.inx` binary buffer.
pub fn write_puppet(puppet: &Puppet) -> Result<Vec<u8>, FmtError> {
    let mut out = Vec::new();
    out.write_all(MAGIC_BYTES)?;

    let json = serde_json::to_vec(puppet)?;
    out.write_u32::<BigEndian>(json.len() as u32)?;
    out.write_all(&json)?;

    out.write_all(TEX_SECTION)?;
    out.write_u32::<BigEndian>(puppet.texture_slots.len() as u32)?;
    for slot in &puppet.texture_slots {
        out.write_u32::<BigEndian>(slot.data.len() as u32)?;
        out.write_u8(slot.encoding as u8)?;
        out.write_all(&slot.data)?;
    }

    if !puppet.ext_data.is_empty() {
        out.write_all(EXT_SECTION)?;
        out.write_u32::<BigEndian>(puppet.ext_data.len() as u32)?;
        for (name, data) in &puppet.ext_data {
            let nb = name.as_bytes();
            out.write_u32::<BigEndian>(nb.len() as u32)?;
            out.write_all(nb)?;
            out.write_u32::<BigEndian>(data.len() as u32)?;
            out.write_all(data)?;
        }
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inp_roundtrip_preserves_puppet_and_ext_sect() {
        let mut puppet = Puppet::new_demo();
        puppet
            .ext_data
            .push(("creator.note".to_string(), b"hello-android".to_vec()));

        let bytes = write_puppet(&puppet).expect("write_puppet failed");
        assert_eq!(&bytes[..8], MAGIC_BYTES);

        let decoded = read_puppet(&bytes).expect("read_puppet failed");
        assert_eq!(decoded.meta, puppet.meta);
        assert_eq!(decoded.nodes, puppet.nodes);
        assert_eq!(decoded.texture_slots, puppet.texture_slots);
        assert_eq!(decoded.ext_data, puppet.ext_data);
        assert_eq!(decoded.param.len(), puppet.param.len());
    }

    #[test]
    fn rejects_invalid_magic() {
        let err = read_puppet(b"NOT_INP_0000").unwrap_err();
        assert!(matches!(err, FmtError::InvalidMagic));
    }
}
