//! Reads and validates a `dstl 1` access log (FORMAT.md).

pub const NONE: u32 = u32::MAX;
pub const LINE: u64 = 64;

#[derive(Clone, Copy, Debug)]
pub struct Rec {
    pub addr: u64,
    pub dep: u32,
    pub size: u16,
    pub kind: u8,
    pub stage: u8,
}

impl Rec {
    pub fn is_load(&self) -> bool {
        self.kind == 0
    }
    /// the cache lines the access touches (`LINE`-byte lines), first and last
    pub fn lines(&self) -> (u64, u64) {
        (self.addr / LINE, (self.addr + u64::from(self.size) - 1) / LINE)
    }
}

#[derive(Clone, Debug)]
pub struct Region {
    pub id: u8,
    pub name: String,
    pub base: u64,
    pub bytes: u64,
}

#[derive(Clone, Debug)]
pub struct Log {
    pub meta: Vec<(String, String)>,
    pub regions: Vec<Region>,
    /// stage names by id
    pub stages: Vec<String>,
    pub recs: Vec<Rec>,
}

fn bad(path: &std::path::Path, why: impl std::fmt::Display) -> String {
    format!("{}: {why}", path.display())
}

impl Log {
    pub fn read(path: &std::path::Path) -> Result<Log, String> {
        let data = std::fs::read(path).map_err(|e| bad(path, e))?;
        let mut pos = 0usize;
        let mut line = || -> Option<String> {
            let rest = &data[pos..];
            let k = rest.iter().position(|&b| b == b'\n')?;
            pos += k + 1;
            Some(String::from_utf8_lossy(&rest[..k]).into_owned())
        };
        if line().as_deref() != Some("dstl 1") {
            return Err(bad(path, "not a dstl 1 log"));
        }
        let (mut meta, mut regions, mut stages, mut count) = (vec![], vec![], vec![String::new(); 256], None);
        let mut max_stage = 0usize;
        loop {
            let l = line().ok_or_else(|| bad(path, "header without end"))?;
            if l.starts_with('#') {
                continue;
            }
            let mut w = l.splitn(2, ' ');
            let (key, rest) = (w.next().unwrap_or(""), w.next().unwrap_or(""));
            match key {
                "end" => break,
                "meta" => {
                    let mut kv = rest.splitn(2, ' ');
                    meta.push((kv.next().unwrap_or("").to_string(), kv.next().unwrap_or("").to_string()));
                }
                "region" => {
                    let f: Vec<&str> = rest.split(' ').collect();
                    if f.len() != 4 {
                        return Err(bad(path, format!("bad region line: {l}")));
                    }
                    let id: u8 = f[0].parse().map_err(|_| bad(path, &l))?;
                    let base = u64::from_str_radix(f[2].trim_start_matches("0x"), 16).map_err(|_| bad(path, &l))?;
                    let bytes: u64 = f[3].parse().map_err(|_| bad(path, &l))?;
                    regions.push(Region { id, name: f[1].to_string(), base, bytes });
                }
                "stage" => {
                    let f: Vec<&str> = rest.split(' ').collect();
                    let id: usize = f[0].parse().map_err(|_| bad(path, &l))?;
                    if id > 255 || f.len() != 2 {
                        return Err(bad(path, &l));
                    }
                    stages[id] = f[1].to_string();
                    max_stage = max_stage.max(id + 1);
                }
                "records" => count = Some(rest.parse::<usize>().map_err(|_| bad(path, &l))?),
                _ => return Err(bad(path, format!("unknown header line: {l}"))),
            }
        }
        stages.truncate(max_stage);
        let count = count.ok_or_else(|| bad(path, "no records line"))?;
        if data.len() - pos != 16 * count {
            return Err(bad(path, format!("{} record bytes, {} records declared", data.len() - pos, count)));
        }
        let mut recs = Vec::with_capacity(count);
        for (i, c) in data[pos..].chunks_exact(16).enumerate() {
            let r = Rec {
                addr: u64::from_le_bytes(c[0..8].try_into().unwrap()),
                dep: u32::from_le_bytes(c[8..12].try_into().unwrap()),
                size: u16::from_le_bytes(c[12..14].try_into().unwrap()),
                kind: c[14],
                stage: c[15],
            };
            if r.size == 0 || r.kind > 1 || usize::from(r.stage) >= stages.len().max(1) {
                return Err(bad(path, format!("record {i} malformed: {r:?}")));
            }
            if r.dep != NONE && (r.dep as usize >= i || recs.get(r.dep as usize).is_some_and(|d: &Rec| !d.is_load())) {
                return Err(bad(path, format!("record {i}: dep {} is not an earlier load", r.dep)));
            }
            recs.push(r);
        }
        regions.sort_by_key(|r| r.base);
        for w in regions.windows(2) {
            if w[0].base + w[0].bytes > w[1].base {
                return Err(bad(path, format!("regions {} and {} overlap", w[0].name, w[1].name)));
            }
        }
        Ok(Log { meta, regions, stages, recs })
    }

    /// the records of one stage alone, dependences remapped (one on a dropped record becomes none)
    /// What if region `name`'s elements were `num/den` their size: every access in it moves to
    /// `base + offset * num / den` with its size scaled the same way (at least one byte), and
    /// the region shrinks or grows with it. Knows nothing of the code: a question a projector
    /// can ask of any distillate (e.g. 16-bit instead of 32-bit links: `1/2`).
    pub fn scale_region(&self, name: &str, num: u64, den: u64) -> Log {
        let g = self.regions.iter().find(|g| g.name == name).unwrap_or_else(|| panic!("no region {name}")).clone();
        let mut out = Log { meta: self.meta.clone(), regions: self.regions.clone(), stages: self.stages.clone(), recs: self.recs.clone() };
        for r in out.recs.iter_mut() {
            if r.addr >= g.base && r.addr < g.base + g.bytes {
                r.addr = g.base + (r.addr - g.base) * num / den;
                r.size = ((u64::from(r.size) * num / den).max(1)) as u16;
            }
        }
        for h in out.regions.iter_mut() {
            if h.name == name {
                h.bytes = (h.bytes * num / den).max(1);
            }
        }
        out.meta.push(("scaled".into(), format!("{name} {num}/{den}")));
        out
    }

    pub fn only_stage(&self, name: &str) -> Log {
        // `name` may list several stages, separated by commas
        let keep: Vec<bool> = self.recs.iter().map(|r| name.split(',').any(|n| self.stage_name(r.stage) == n)).collect();
        let mut idx = vec![NONE; self.recs.len()];
        let mut recs = Vec::new();
        for (i, r) in self.recs.iter().enumerate() {
            if keep[i] {
                idx[i] = recs.len() as u32;
                let mut r = *r;
                r.dep = if r.dep == NONE { NONE } else { idx[r.dep as usize] };
                recs.push(r);
            }
        }
        Log { meta: self.meta.clone(), regions: self.regions.clone(), stages: self.stages.clone(), recs }
    }

    pub fn meta(&self, key: &str) -> Option<&str> {
        self.meta.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    pub fn stage_name(&self, s: u8) -> &str {
        self.stages.get(usize::from(s)).map_or("?", |x| x.as_str())
    }

    /// the region holding `addr`, if any
    pub fn region_of(&self, addr: u64) -> Option<&Region> {
        let i = self.regions.partition_point(|r| r.base <= addr);
        let r = self.regions.get(i.checked_sub(1)?)?;
        (addr < r.base + r.bytes).then_some(r)
    }
}
