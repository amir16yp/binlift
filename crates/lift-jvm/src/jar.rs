//! Reads the files of a jar, which is a zip archive.

use crate::inflate::inflate;
use anyhow::{bail, Context, Result};

fn le16(b: &[u8], at: usize) -> usize {
    b.get(at..at + 2).map_or(0, |v| u16::from_le_bytes([v[0], v[1]]) as usize)
}
fn le32(b: &[u8], at: usize) -> usize {
    b.get(at..at + 4).map_or(0, |v| u32::from_le_bytes([v[0], v[1], v[2], v[3]]) as usize)
}

/// Every file with its name, by the directory at the end.
pub fn entries(b: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    let end = (0..b.len().saturating_sub(21))
        .rev()
        .find(|&i| b[i..].starts_with(b"PK\x05\x06"))
        .context("not a zip archive")?;
    let (count, mut at) = (le16(b, end + 10), le32(b, end + 16));
    let mut out = vec![];
    for _ in 0..count {
        let method = le16(b, at + 10);
        let (packed, size, local) = (le32(b, at + 20), le32(b, at + 24), le32(b, at + 42));
        let n = le16(b, at + 28);
        let name = String::from_utf8_lossy(b.get(at + 46..at + 46 + n).context("bad jar")?).into_owned();
        at += 46 + n + le16(b, at + 30) + le16(b, at + 32);
        if name.ends_with('/') {
            continue;
        }
        let data = local + 30 + le16(b, local + 26) + le16(b, local + 28);
        let raw = b.get(data..data + packed).context("bad jar")?;
        let bytes = match method {
            0 => raw.to_vec(),
            8 => inflate(raw, size).with_context(|| format!("cannot unpack {name}"))?,
            m => bail!("{name} is packed by method {m}"),
        };
        out.push((name, bytes));
    }
    Ok(out)
}
