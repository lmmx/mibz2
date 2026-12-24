import re, shutil

for arm in ("tabl", "tabw"):
    p = f"src/{arm}/block.rs"
    s = open(p).read()
    s = s.replace("#[inline(always)]\n#[inline(always)]", "#[inline(always)]")
    i = s.find("    let mut lens = [[0u8; MAX_ALPHA]; MAX_GROUPS];")
    j = s.find("    let eob = (alpha - 1) as u16;", i)
    s = (
        s[:i]
        + """    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..n_groups {
        if let Err(k) = read_lengths(&mut r, data, &mut lens[..alpha]) {
            br.set(r);
            return Err(k);
        }
        if (used_groups >> g) & 1 != 0 {
            // whether the group decodes enough symbols to repay a wide root's build
            let runs = &scratch.runs[..n_runs];
            let busy = || {
                let mut n = 0usize;
                runs.iter().any(|&(h, m)| {
                    n += if h as usize == g { m as usize } else { 0 };
                    n >= 256
                })
            };
            scratch.tables[g].build_into(&lens[..alpha], build_pairs, build_triples, busy);
        }
    }

"""
        + s[j:]
    )
    open(p, "w").write(s)
    p = f"src/{arm}/huff.rs"
    s = open(p).read()
    s = s.replace(
        "build_triples: bool, wide: bool) {",
        "build_triples: bool, busy: impl FnOnce() -> bool) {",
        1,
    )
    s = s.replace(
        "        self.bits = if wide { WIDE_BITS } else { LUT_BITS };\n",
        """        let root = max_l.min(LUT_BITS as usize);
        let covered = if min_l > root { 0 } else { (limit[root] + 1) << (LUT_BITS as usize - root) };
        let wide = build_triples && LUT_LEN as i32 - covered >= TH.load(std::sync::atomic::Ordering::Relaxed) && busy();
        if wide { NW.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
        self.bits = if wide { WIDE_BITS } else { LUT_BITS };
""",
    )
    i = s.find("        self.fill_lut(min_l as u32")
    j = s.find("    /// Upgrade pair entries", i)
    s = (
        s[:i]
        + """        if wide {
            self.fill_lut::<WIDE_BITS>(min_l as u32, max_l, build_pairs);
            self.fill_triples::<WIDE_BITS>(min_l as u32);
        } else {
            self.fill_lut::<LUT_BITS>(min_l as u32, max_l, build_pairs);
            if build_pairs && build_triples {
                self.fill_triples::<LUT_BITS>(min_l as u32);
            }
        }
    }

"""
        + s[j:]
    )
    i = s.find("    fn fill_triples(")
    j = s.find("    #[inline(always)]\n    pub(crate) fn wide", i)
    s = (
        s[:i]
        + s[i:j]
        .replace("self.bits", "B")
        .replace("fn fill_triples(", "fn fill_triples<const B: u32>(")
        .replace("fn fill_lut(", "fn fill_lut<const B: u32>(")
        + s[j:]
    )
    open(p, "w").write(s)
p = "src/bin/ab.rs"
s = open(p).read()
s = s.replace("let nw=tab::", "let nw=tabw::")
open(p, "w").write(s)
