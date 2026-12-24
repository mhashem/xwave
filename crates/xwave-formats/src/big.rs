//! Reader and writer for `.big` archives.
//!
//! Layout: magic `BIGF`/`BIG4`, total size (little-endian), file count and
//! index size (both big-endian), then one index entry per file: offset and
//! size (big-endian) followed by a NUL-terminated name.

use std::{collections::BTreeMap, fmt};

const HEADER_LEN: usize = 16;

#[derive(Debug, PartialEq, Eq)]
pub enum BigError {
    BadMagic,
    Truncated,
    /// An index entry points outside the archive.
    OutOfBounds(String),
    TooLarge,
}

impl fmt::Display for BigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMagic => write!(f, "not a .big archive"),
            Self::Truncated => write!(f, "archive ends unexpectedly"),
            Self::OutOfBounds(name) => write!(f, "entry '{name}' points outside the archive"),
            Self::TooLarge => write!(f, "archive would exceed 4 GiB"),
        }
    }
}

impl std::error::Error for BigError {}

/// An opened archive. It borrows the bytes (`'a`), so no file is copied.
#[derive(Debug)]
pub struct BigArchive<'a> {
    files: BTreeMap<String, &'a [u8]>,
}

impl<'a> BigArchive<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, BigError> {
        match data.get(..4).ok_or(BigError::Truncated)? {
            b"BIGF" | b"BIG4" => {}
            _ => return Err(BigError::BadMagic),
        }
        let count = read_u32_be(data, 8)?;
        let mut pos = HEADER_LEN;
        let mut files = BTreeMap::new();
        for _ in 0..count {
            let offset = read_u32_be(data, pos)? as usize;
            let size = read_u32_be(data, pos + 4)? as usize;
            pos += 8;
            let rest = data.get(pos..).ok_or(BigError::Truncated)?;
            let len = rest.iter().position(|&b| b == 0).ok_or(BigError::Truncated)?;
            let name = String::from_utf8_lossy(&rest[..len]).into_owned();
            pos += len + 1;
            let content = offset
                .checked_add(size)
                .and_then(|end| data.get(offset..end))
                .ok_or_else(|| BigError::OutOfBounds(name.clone()))?;
            files.insert(normalize(&name), content);
        }
        Ok(Self { files })
    }

    /// Looks a file up, ignoring case and slash direction.
    pub fn get(&self, name: &str) -> Option<&'a [u8]> {
        self.files.get(&normalize(name)).copied()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }
}

/// Packs files into a `BIGF` archive.
pub fn write(files: &[(&str, &[u8])]) -> Result<Vec<u8>, BigError> {
    let to_u32 = |n: usize| u32::try_from(n).map_err(|_| BigError::TooLarge);
    let index_len: usize = files.iter().map(|(name, _)| 8 + name.len() + 1).sum();
    let data_start = HEADER_LEN + index_len;
    let total = data_start + files.iter().map(|(_, d)| d.len()).sum::<usize>();

    let mut out = Vec::with_capacity(total);
    out.extend(b"BIGF");
    out.extend(to_u32(total)?.to_le_bytes());
    out.extend(to_u32(files.len())?.to_be_bytes());
    out.extend(to_u32(data_start)?.to_be_bytes());
    let mut offset = data_start;
    for (name, content) in files {
        out.extend(to_u32(offset)?.to_be_bytes());
        out.extend(to_u32(content.len())?.to_be_bytes());
        out.extend(name.as_bytes());
        out.push(0);
        offset += content.len();
    }
    for (_, content) in files {
        out.extend(*content);
    }
    Ok(out)
}

fn normalize(name: &str) -> String {
    name.replace('\\', "/").to_ascii_lowercase()
}

fn read_u32_be(data: &[u8], at: usize) -> Result<u32, BigError> {
    data.get(at..at + 4)
        .and_then(|b| b.try_into().ok())
        .map(u32::from_be_bytes)
        .ok_or(BigError::Truncated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_ignores_case_and_slashes() {
        let bytes = write(&[("Data\\Units.ini", b"hello"), ("empty.txt", b"")]).unwrap();
        let big = BigArchive::parse(&bytes).unwrap();
        assert_eq!(big.get("data/units.INI"), Some(&b"hello"[..]));
        assert_eq!(big.get("empty.txt"), Some(&b""[..]));
        assert_eq!(big.get("missing"), None);
        assert_eq!(big.names().count(), 2);
    }

    #[test]
    fn broken_archives_are_errors_not_panics() {
        assert_eq!(BigArchive::parse(b"PK\x03\x04").unwrap_err(), BigError::BadMagic);
        let good = write(&[("a", b"1234")]).unwrap();
        for len in 0..good.len() {
            assert!(BigArchive::parse(&good[..len]).is_err(), "cut at {len}");
        }
    }

    #[test]
    fn entry_outside_the_file_is_rejected() {
        let mut bytes = write(&[("a", b"1234")]).unwrap();
        bytes[16..20].copy_from_slice(&u32::MAX.to_be_bytes());
        assert_eq!(BigArchive::parse(&bytes).unwrap_err(), BigError::OutOfBounds("a".into()));
    }
}
