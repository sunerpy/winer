//! IPv4 → province, from ip2region's offline database (github.com/lionsoul2014/ip2region,
//! `Apache-2.0 OR MIT`), read whole into memory once. A small searcher of the xdb format (version
//! 3, IPv4), written against the project's own Rust binding at commit `f1781b7f`
//! (`binding/rust/ip2region/src/searcher.rs` and `maker/rust/maker/src/header.rs`, Apache-2.0;
//! `THIRD_PARTY_NOTICES.md`):
//!
//! - a 256-byte header: version (u16), index policy (u16), creation time (u32), the first and the
//!   last segment's offsets (u32), the IP version (u16, 4) and the pointer size (u16), little-endian;
//! - a vector index of 256 × 256 cells of 8 bytes, one per first two octets: the offsets of the
//!   cell's first segment and of the end of its last;
//! - segments of 14 bytes: the first and the last address (u32, little-endian), the region's length
//!   (u16) and offset (u32); the region is `国家|省份|城市|ISP|CC` in UTF-8.
//!
//! What is kept of it is the province alone (the country abroad): [`Xdb::region_of`]. The address
//! is looked up and forgotten.

use std::{
    fmt, fs, io,
    net::{IpAddr, Ipv4Addr},
    path::Path,
};

const HEADER: usize = 256;
const CELL: usize = 8;
const CELLS: usize = 256 * 256;
const VECTOR: usize = CELLS * CELL;
const SEGMENT: usize = 14;
const VERSION: u16 = 3;
const IP_V4: u16 = 4;

/// The database, whole.
pub struct Xdb {
    data: Vec<u8>,
}

impl fmt::Debug for Xdb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Xdb({} bytes)", self.data.len())
    }
}

/// Why a file is not an IPv4 xdb of version 3.
#[derive(Debug, PartialEq, Eq)]
pub enum XdbError {
    Short,
    Version(u16),
    IpVersion(u16),
}

impl fmt::Display for XdbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Short => f.write_str("the file is shorter than its header and vector index"),
            Self::Version(version) => write!(f, "xdb version {version}, not {VERSION}"),
            Self::IpVersion(version) => write!(f, "an IPv{version} database, not IPv4"),
        }
    }
}

impl std::error::Error for XdbError {}

fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

impl Xdb {
    pub fn open(path: &Path) -> io::Result<Self> {
        Self::from_bytes(fs::read(path)?).map_err(io::Error::other)
    }

    pub fn from_bytes(data: Vec<u8>) -> Result<Self, XdbError> {
        if data.len() < HEADER + VECTOR {
            return Err(XdbError::Short);
        }
        let version = u16_at(&data, 0).unwrap_or_default();
        if version != VERSION {
            return Err(XdbError::Version(version));
        }
        let ip_version = u16_at(&data, 16).unwrap_or_default();
        if ip_version != IP_V4 {
            return Err(XdbError::IpVersion(ip_version));
        }
        Ok(Self { data })
    }

    /// The region string of `ip`, `None` where the database has none.
    pub fn lookup(&self, ip: Ipv4Addr) -> Option<&str> {
        let [a, b, _, _] = ip.octets();
        let cell = HEADER + (usize::from(a) * 256 + usize::from(b)) * CELL;
        let start = u32_at(&self.data, cell)? as usize;
        let end = u32_at(&self.data, cell + 4)? as usize;
        if start == 0 || end <= start {
            return None;
        }
        let value = u32::from(ip);
        let (mut low, mut high) = (0usize, (end - start) / SEGMENT);
        // `high` is one past the cell's last segment.
        while low < high {
            let middle = (low + high) / 2;
            let at = start + middle * SEGMENT;
            let first = u32_at(&self.data, at)?;
            let last = u32_at(&self.data, at + 4)?;
            if value < first {
                high = middle;
            } else if value > last {
                low = middle + 1;
            } else {
                let length = usize::from(u16_at(&self.data, at + 8)?);
                let offset = u32_at(&self.data, at + 10)? as usize;
                let region = self.data.get(offset..offset + length)?;
                return std::str::from_utf8(region).ok();
            }
        }
        None
    }

    /// What is kept of `ip`: the province in China (中国 alone where the province is unknown), the
    /// country elsewhere, `''` where nothing is known. IPv6 is not looked up (the report host has
    /// no AAAA record).
    pub fn region_of(&self, ip: IpAddr) -> String {
        let IpAddr::V4(ip) = ip else {
            return String::new();
        };
        self.lookup(ip).map(kept).unwrap_or_default()
    }
}

/// The part of a region string that is kept.
pub fn kept(region: &str) -> String {
    let mut fields = region.split('|');
    let country = fields.next().unwrap_or_default();
    let province = fields.next().unwrap_or_default();
    let known = |field: &str| !field.is_empty() && field != "0";
    if country == "中国" {
        if known(province) {
            province.to_owned()
        } else {
            country.to_owned()
        }
    } else if known(country) {
        country.to_owned()
    } else {
        String::new()
    }
}

/// An xdb of version 3 for `table` (first address, last address, region), as ip2region's maker
/// writes one: each range cut where its first two octets change. For the tests and the privacy
/// check (`scripts/privacy-check.sh`), which run against a known table instead of the real data.
pub fn build(table: &[(Ipv4Addr, Ipv4Addr, &str)]) -> Vec<u8> {
    let mut regions: Vec<u8> = Vec::new();
    let mut offsets = std::collections::HashMap::new();
    let base = HEADER + VECTOR;
    for (_, _, region) in table {
        offsets.entry(*region).or_insert_with(|| {
            let at = base + regions.len();
            regions.extend_from_slice(region.as_bytes());
            at as u32
        });
    }
    let segments_at = base + regions.len();
    let mut segments = Vec::new();
    let mut vector = vec![0u8; VECTOR];
    for (first, last, region) in table {
        let (mut from, to) = (u32::from(*first), u32::from(*last));
        loop {
            let cell_end = from | 0xffff;
            let until = cell_end.min(to);
            let at = (segments_at + segments.len()) as u32;
            let cell = ((from >> 16) as usize) * CELL;
            if vector[cell..cell + 4] == [0; 4] {
                vector[cell..cell + 4].copy_from_slice(&at.to_le_bytes());
            }
            vector[cell + 4..cell + 8].copy_from_slice(&(at + SEGMENT as u32).to_le_bytes());
            segments.extend_from_slice(&from.to_le_bytes());
            segments.extend_from_slice(&until.to_le_bytes());
            segments.extend_from_slice(&(region.len() as u16).to_le_bytes());
            segments.extend_from_slice(&offsets[region].to_le_bytes());
            if until == to {
                break;
            }
            from = until + 1;
        }
    }
    let mut data = vec![0u8; HEADER];
    data[0..2].copy_from_slice(&VERSION.to_le_bytes());
    data[2..4].copy_from_slice(&1u16.to_le_bytes());
    data[8..12].copy_from_slice(&(segments_at as u32).to_le_bytes());
    let last = (segments_at + segments.len() - SEGMENT) as u32;
    data[12..16].copy_from_slice(&last.to_le_bytes());
    data[16..18].copy_from_slice(&IP_V4.to_le_bytes());
    data[18..20].copy_from_slice(&4u16.to_le_bytes());
    data.extend_from_slice(&vector);
    data.extend_from_slice(&regions);
    data.extend_from_slice(&segments);
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v4(text: &str) -> Ipv4Addr {
        text.parse().unwrap()
    }

    fn sample() -> Xdb {
        Xdb::from_bytes(build(&[
            (v4("1.0.0.0"), v4("1.0.0.255"), "澳大利亚|0|0|0|AU"),
            (
                v4("36.96.0.0"),
                v4("36.99.255.255"),
                "中国|广东省|深圳市|电信|CN",
            ),
            (v4("36.100.0.0"), v4("36.100.0.255"), "中国|0|0|0|CN"),
            (
                v4("8.8.8.0"),
                v4("8.8.8.255"),
                "United States|California|0|Google|US",
            ),
            (v4("100.64.0.0"), v4("100.64.0.255"), "0|0|0|内网IP|0"),
        ]))
        .unwrap()
    }

    #[test]
    fn a_built_database_answers_every_range_across_its_cells() {
        let xdb = sample();
        assert_eq!(
            xdb.lookup(v4("36.96.0.0")),
            Some("中国|广东省|深圳市|电信|CN")
        );
        assert_eq!(
            xdb.lookup(v4("36.97.128.1")),
            Some("中国|广东省|深圳市|电信|CN"),
            "a later cell"
        );
        assert_eq!(
            xdb.lookup(v4("36.99.255.255")),
            Some("中国|广东省|深圳市|电信|CN")
        );
        assert_eq!(xdb.lookup(v4("1.0.0.77")), Some("澳大利亚|0|0|0|AU"));
        assert_eq!(
            xdb.lookup(v4("1.0.1.0")),
            None,
            "past the range in the same cell"
        );
        assert_eq!(xdb.lookup(v4("9.9.9.9")), None, "an empty cell");
    }

    #[test]
    fn the_province_is_kept_in_china_and_the_country_elsewhere() {
        let xdb = sample();
        let region = |text: &str| xdb.region_of(IpAddr::V4(v4(text)));
        assert_eq!(region("36.96.1.2"), "广东省");
        assert_eq!(region("36.100.0.1"), "中国", "a province unknown");
        assert_eq!(region("8.8.8.8"), "United States");
        assert_eq!(region("1.0.0.1"), "澳大利亚");
        assert_eq!(region("100.64.0.1"), "", "nothing known");
        assert_eq!(region("9.9.9.9"), "", "not in the database");
        assert_eq!(
            xdb.region_of("2001:db8::1".parse().unwrap()),
            "",
            "IPv6 is not looked up"
        );
        assert_eq!(kept(""), "");
    }

    #[test]
    fn a_file_of_another_kind_is_refused() {
        assert_eq!(Xdb::from_bytes(vec![0; 100]).unwrap_err(), XdbError::Short);
        let mut old = build(&[(v4("1.0.0.0"), v4("1.0.0.255"), "x")]);
        old[0] = 2;
        assert_eq!(Xdb::from_bytes(old).unwrap_err(), XdbError::Version(2));
        let mut v6 = build(&[(v4("1.0.0.0"), v4("1.0.0.255"), "x")]);
        v6[16] = 6;
        assert_eq!(Xdb::from_bytes(v6).unwrap_err(), XdbError::IpVersion(6));
    }
}
