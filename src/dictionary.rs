//! Optional MTD1 dictionaries live beside the executable. Each lookup reads
//! only the header and the records on its binary-search path.
use std::{
    cmp::Ordering,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
};

const EN_ZH: &str = "en-zh.mtd";
const ZH_EN: &str = "zh-en.mtd";
const MAX_RECORD: u32 = 65_536;

pub fn directory() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join("dictionaries"))
}

pub fn counts() -> (u32, u32) {
    let count = |name| Dictionary::open(name).map_or(0, |d| d.count);
    (count(EN_ZH), count(ZH_EN))
}

pub fn lookup(source: &str, target: &str, text: &str) -> Option<Vec<String>> {
    let name = match (source, target) {
        ("en", "zh") => EN_ZH,
        ("zh", "en") => ZH_EN,
        _ => return None,
    };
    let text = text.trim();
    if text.is_empty() || text.len() > 256 || text.contains(['\r', '\n', '\0']) {
        return None;
    }
    // Match a whole entry (including a compound or idiom), never translate
    // individual words from a sentence and concatenate their definitions.
    let mut key = text.split_whitespace().collect::<Vec<_>>().join(" ");
    key.make_ascii_lowercase();
    key = key.replace(['‘', '’'], "'").replace(['‐', '‑'], "-");
    Dictionary::open(name)?.find(&key)
}

fn read_u32(file: &mut File) -> Option<u32> {
    let mut bytes = [0; 4];
    file.read_exact(&mut bytes).ok()?;
    Some(u32::from_le_bytes(bytes))
}

struct Dictionary {
    file: File,
    count: u32,
    first: u32,
    end: u32,
}

impl Dictionary {
    fn open(name: &str) -> Option<Self> {
        let mut file = File::open(directory()?.join(name)).ok()?;
        let end = u32::try_from(file.metadata().ok()?.len()).ok()?;
        let mut magic = [0; 4];
        file.read_exact(&mut magic).ok()?;
        if magic != *b"MTD1" {
            return None;
        }
        // Magic, count, then count + 1 absolute little-endian offsets.
        let count = read_u32(&mut file)?;
        let first = count.checked_mul(4)?.checked_add(12)?;
        if count == 0 || first >= end || read_u32(&mut file)? != first {
            return None;
        }
        file.seek(SeekFrom::Start(u64::from(first) - 4)).ok()?;
        if read_u32(&mut file)? != end {
            return None;
        }
        Some(Self {
            file,
            count,
            first,
            end,
        })
    }

    fn find(mut self, key: &str) -> Option<Vec<String>> {
        let mut buf = Vec::new();
        let (mut lo, mut hi) = (0, self.count);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let index = 8 + u64::from(mid) * 4;
            self.file.seek(SeekFrom::Start(index)).ok()?;
            let start = read_u32(&mut self.file)?;
            let stop = read_u32(&mut self.file)?;
            let len = stop.checked_sub(start)?;
            if start < self.first || stop > self.end || !(3..=MAX_RECORD).contains(&len) {
                return None;
            }
            self.file.seek(SeekFrom::Start(start.into())).ok()?;
            buf.resize(len as usize, 0);
            self.file.read_exact(&mut buf).ok()?;
            let line = std::str::from_utf8(&buf).ok()?;
            let (word, meanings) = line.split_once('\t')?;
            match word.cmp(key) {
                Ordering::Less => lo = mid + 1,
                Ordering::Greater => hi = mid,
                Ordering::Equal => {
                    let mut out = Vec::new();
                    for value in meanings.split('\t') {
                        if out.len() == 16
                            || value.trim().is_empty()
                            || value.chars().any(char::is_control)
                        {
                            return None;
                        }
                        out.push(value.to_owned());
                    }
                    return Some(out);
                }
            }
        }
        None
    }
}
