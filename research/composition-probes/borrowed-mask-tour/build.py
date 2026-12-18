"""Overlay the pinned Open kernel in target/. Reuse #3200's driver and build."""

import hashlib
import runpy
import shutil
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
root = here.parents[2]
prev = here.parent / "out-tail-packed-tour-inline-flat"
base = runpy.run_path(str(prev / "build.py"))
swap = base["swap"]
target = root / "target/borrowed-mask-tour"


def patch(arm, op, tour):
    if arm in ("unit16", "unit8", "fast16", "fast32"):
        ep = op.parent / "open/endpoint/out_scratch_flat.rs"
        s = ep.read_text()
        start = s.index("        // `hdr`")
        end = s.index("        let mut cursors", start)
        s = (
            s[:start]
            + """
        use super::super::out_tail_tour::{record, UNIT};
        let live = &edges[4*ns..4*ns+live_nodes_words];
        let bits = (u32::BITS - (stats.retained as u32 - 1).leading_zeros()).max(1);
        let ceiling = ((1usize << (31-bits)).min(65535) * UNIT).min(96 * 1024);
        if ceiling < 256 * UNIT { return None; }
        spelling.reserve_exact(96 * 1024 + 32);
        spelling.resize(256 * UNIT, 0);
        for (i,chunk) in spelling.chunks_exact_mut(UNIT).enumerate() {
            chunk[0] = 1;
            chunk[1] = i as u8;
        }
"""
            + s[end:]
        )
        start = s.index("                } else if wlen < INLINE {")
        end = s.index("                bands.push", start)
        s = (
            s[:start]
            + """                } else {
                    record(spelling, tape.bytes(p,wlen), a as u8, ceiling)?
                };
"""
            + s[end:]
        )
        s = s.replace(
            "        Some(cursors)\n",
            """        inline16.clear();
        lens.resize(spelling.len()/UNIT, 0);
        spelling.resize(spelling.len()+32, 0);
        Some(cursors)\n""",
            1,
        )
        ep.write_text(s)
        swap(
            op,
            "        let use_lanes = self.predecessor.is_none()",
            """        if self.inline16.is_empty() {
            out_tail_tour::restore(&mut self.inline16, &mut self.lens, &self.spelling);
        }
        let use_lanes = self.predecessor.is_none()""",
        )
        swap(
            tour,
            "        let ok = self.spell_out",
            """        if slots.is_empty() {
            let ok = self.address_spell(&path,&seg_head,&seg_tail,&seg_tail_len,back_top,long,n,out,links);
            return ok;
        }
        let ok = self.spell_out""",
        )
        unit = arm[4:] if arm.startswith("unit") else "16"
        tour.write_text(
            tour.read_text()
            + (here / "address.rs")
            .read_text()
            .replace("UNIT: usize = 16", f"UNIT: usize = {unit}")
        )
        if arm.startswith("fast"):
            swap(ep, "{record, UNIT}", "{deposit, UNIT}")
            swap(
                ep,
                "spelling.resize(256 * UNIT, 0);",
                """spelling.resize(96 * 1024 + 32, 0);
        let mut pos = 256 * UNIT;""",
            )
            swap(
                ep,
                "record(spelling, tape.bytes(p,wlen), a as u8, ceiling)?",
                "deposit(spelling, &mut pos, tape.v, p,wlen, a as u8, ceiling)?",
            )
            swap(
                ep, "lens.resize(spelling.len()/UNIT, 0);", "lens.resize(pos/UNIT, 0);"
            )
            swap(
                ep,
                "spelling.resize(spelling.len()+32, 0);",
                "spelling.truncate(pos+32);",
            )
            s = tour.read_text()
            start = s.index("#[inline]\npub(super) fn record")
            end = s.index("#[inline]\nfn range", start)
            s = s[:start] + s[end:]
            start = s.index("#[inline(always)]\nfn transfer")
            end = s.index("impl Arena", start)
            fast = (
                (here / "fast.rs")
                .read_text()
                .replace("HEAD: usize = 32", "HEAD: usize = " + arm[4:])
            )
            tour.write_text(s[:start] + fast + s[end:])
        return
    if arm == "price":
        swap(
            op,
            "if self.tour.try_walk(",
            """{
            let mut hist = [0usize; 5];
            let mut sizes = [256usize; 2];
            let mut prev = 0;
            for b in &self.bands {
                let code = b.code() as usize;
                let n = if self.lens[code] == LONG { long_word(&self.inline16[code], &self.spelling).len() } else { self.lens[code] as usize };
                let bucket = match n {1 => 0, 2..=16 => 1, 17..=32 => 2, 33..=255 => 3, _ => 4};
                hist[bucket] += (b.end() - prev) as usize;
                prev = b.end();
                if n > 1 {
                    for i in 0..2 { sizes[i] += (n + if n < 255 {1} else {5}).div_ceil(8 << i); }
                }
            }
            eprintln!("price {bits} {} {} {} {} {} {} {}",sizes[0],sizes[1],hist[0],hist[1],hist[2],hist[3],hist[4]);
        }
        if self.tour.try_walk(""",
        )
        return
    assert arm in ("borrow", "grow")
    growth = (
        """
        if self.predecessor.is_none() && self.extra.is_empty() && (16..=18).contains(&bits) {
            let size = 1usize << bits;
            if size > self.edges.len() {
                self.edges.reserve_exact(size - self.edges.len());
                self.edges.resize(size, 0);
            }
        }
        """
        if arm == "grow"
        else ""
    )
    swap(
        op,
        """if self.tour.try_walk(
            &mut self.edges[..m],""",
        growth
        + """if self.tour.try_walk(
            &mut self.edges, m,""",
    )
    tour.write_text(
        tour.read_text().replace(
            "links: &mut [u32],", "links: &mut [u32], m: usize,", 2
        )
    )
    swap(tour, "(links, root, bits,", "(links, m, root, bits,")
    swap(tour, "let m = links.len();", "", 2)
    swap(
        tour,
        """            links,
            &initial,""",
        """            links, m,
            &initial,""",
    )
    swap(tour, "links: &[u32],", "links: &[u32], m: usize,")
    swap(
        tour,
        """            out,
            links,""",
        """            out,
            &mut links[..m],""",
    )
    s = tour.read_text()
    pos = s.index("            // the measured loop")
    end = s.index("            for lane in 0..LANES {\n                let part", pos)
    old = s[pos:end].replace("links.get", "links[..m].get")
    s = (
        s[:pos]
        + """
            match bits {
                16 if links.len() >= 65536 => quantum::<16>(links, &mut state, &mut batch),
                17 if links.len() >= 131072 => quantum::<17>(links, &mut state, &mut batch),
                18 if links.len() >= 262144 => quantum::<18>(links, &mut state, &mut batch),
                _ => {"""
        + old
        + """}
            }
"""
        + s[end:]
    )
    tour.write_text(s + (here / "quantum.rs").read_text())


def stage(name, folder):
    if not name.isidentifier():
        raise ValueError(f"Invalid overlay name {name!r}")
    folder.mkdir(parents=True, exist_ok=True)
    src = folder / "src"
    shutil.copytree(root / "src", src, dirs_exist_ok=True)
    op = src / "open.rs"
    tour = src / "open/out_tail_tour.rs"
    driver = folder / "driver.rs"
    shutil.copy(prev / "driver.rs", driver)
    swap(
        driver,
        'if route == "seq" {',
        """if route == "serial" {
        let mut rdr = BzReader::new(Cursor::new(data));
        loop {
            let x = rdr.fill_buf().unwrap();
            if x.is_empty() {break;}
            d.feed(x, check);
            let n = x.len();
            rdr.consume(n);
        }
    } else if let Some(t) = route.strip_prefix("vec") {
        let v = mibz2::decode_parallel(data.as_ref(), t.parse().unwrap()).unwrap();
        std::hint::black_box(&v);
        if let Some(raw) = check {
            assert!(v.chunks(raw.len()).all(|x| x == raw));
        }
        d.bytes = v.len();
    } else if route == "seq" {""",
    )
    swap(
        driver,
        "if copies == 4 {",
        'if copies == 4 && bz2_path.ends_with("wikidata.bz2") && !route.starts_with("vec") {',
    )
    swap(
        driver,
        "} else if copies == 1 {",
        '} else if copies == 1 && bz2_path.ends_with("wikidata.bz2") && !route.starts_with("vec") {',
    )
    arm = name.removesuffix("_diag")
    if name.endswith("_diag"):
        swap(
            op,
            "if self.tour.try_walk(",
            """eprintln!("arena {m} {} {} {bits}", self.edges.len(), self.edges.capacity());
        if self.tour.try_walk(""",
        )
        swap(
            tour,
            "let phase1 = self.run_out_u16_v2(",
            """let start = std::time::Instant::now();
        let phase1 = self.run_out_u16_v2(""",
        )
        swap(
            tour,
            "let tape_bytes = num_pages",
            """let ns1 = start.elapsed().as_nanos();
        let end = std::time::Instant::now();
        let tape_bytes = num_pages""",
        )
        swap(
            tour,
            "if !ok {",
            """eprintln!("tour {m} {ns1} {}", end.elapsed().as_nanos());
        if !ok {""",
        )
    if arm.startswith("fold"):
        import folding

        folding.patch(op, driver, arm, swap)
        if arm.endswith("mask"):
            patch("borrow", op, tour)
    elif arm.startswith("dispatch"):
        import dispatch

        dispatch.patch(src, arm, swap)
    elif arm.startswith("packet"):
        import packet

        packet.patch(src, arm, swap)
    elif arm.startswith("cut"):
        import links

        links.patch(src / "open/endpoint/out_scratch_flat.rs", arm, swap)
    elif arm != "stock":
        patch(arm, op, tour)
        if name.endswith("_diag") and arm.startswith("unit"):
            swap(
                tour,
                "            return ok;",
                """            eprintln!("tour {m} {ns1} {}", end.elapsed().as_nanos());
            return ok;""",
            )
    return arm, src, driver


def build(name):
    folder = target / name
    arm, src, driver = stage(name, folder)
    base["build_rlib"].__globals__.update(BASE=folder, BIN=folder)
    opts = ["--cfg", 'feature="out-scratch-flat"']
    if arm.startswith("fold"):
        opts += ["--cfg", 'feature="mtf-fold"']
    lib = base["build_rlib"](name, src, opts)
    if name == "stock":
        base["link_bin"]("api", lib, here / "api.rs", opts, lto=True)
        print("stock api", hashlib.sha256((folder / "api").read_bytes()).hexdigest())
    if arm.startswith("dispatch"):
        flags = [*opts, "--cfg", "dispatch"]
        if arm != "dispatch":
            flags.extend(["--cfg", arm])
        base["link_bin"]("api", lib, here / "api.rs", flags, lto=True)
        print(name, hashlib.sha256((folder / "api").read_bytes()).hexdigest())
        return
    if arm.startswith("packet"):
        driver_opts = [*opts, "--cfg", "packet"]
        if arm != "packet":
            driver_opts.extend(["--cfg", arm])
        base["link_bin"]("api", lib, here / "api.rs", driver_opts, lto=True)
        print(name, hashlib.sha256((folder / "api").read_bytes()).hexdigest())
        return
    base["link_bin"]("run", lib, driver, opts, lto=True)
    print(name, hashlib.sha256((folder / "run").read_bytes()).hexdigest())


if __name__ == "__main__":
    for item in sys.argv[1:]:
        build(item)
