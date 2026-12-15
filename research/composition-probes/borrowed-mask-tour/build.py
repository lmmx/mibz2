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
    if arm == "price":
        swap(op,"if self.tour.try_walk(", """{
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
        if self.tour.try_walk(""")
        return
    assert arm in ("borrow","grow")
    growth = """
        if self.predecessor.is_none() && self.extra.is_empty() && (16..=18).contains(&bits) {
            let size = 1usize << bits;
            if size > self.edges.len() {
                self.edges.reserve_exact(size - self.edges.len());
                self.edges.resize(size, 0);
            }
        }
        """ if arm=="grow" else ""
    swap(op, """if self.tour.try_walk(
            &mut self.edges[..m],""", growth+"""if self.tour.try_walk(
            &mut self.edges, m,""")
    tour.write_text(tour.read_text().replace("links: &mut [u32],", "links: &mut [u32], m: usize,", 2))
    swap(tour, "(links, root, bits,", "(links, m, root, bits,")
    swap(tour, "let m = links.len();", "", 2)
    swap(tour, """            links,
            &initial,""", """            links, m,
            &initial,""")
    swap(tour, "links: &[u32],", "links: &[u32], m: usize,")
    swap(tour, """            out,
            links,""", """            out,
            &mut links[..m],""")
    s = tour.read_text()
    pos = s.index("            // the measured loop")
    end = s.index("            for lane in 0..LANES {\n                let part",pos)
    old = s[pos:end].replace("links.get", "links[..m].get")
    s = s[:pos]+"""
            match bits {
                16 if links.len() >= 65536 => quantum::<16>(links, &mut state, &mut batch),
                17 if links.len() >= 131072 => quantum::<17>(links, &mut state, &mut batch),
                18 if links.len() >= 262144 => quantum::<18>(links, &mut state, &mut batch),
                _ => {"""+old+"""}
            }
""" +s[end:]
    tour.write_text(s+(here / "quantum.rs").read_text())


def build(name):
    folder = target / name
    folder.mkdir(parents=True, exist_ok=True)
    src = folder / "src"
    shutil.copytree(root / "src", src, dirs_exist_ok=True)
    op = src / "open.rs"
    tour = src / "open/out_tail_tour.rs"
    driver = folder / "driver.rs"
    shutil.copy(prev / "driver.rs", driver)
    swap(driver, 'if route == "seq" {', '''if route == "serial" {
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
    } else if route == "seq" {''')
    swap(driver, 'if copies == 4 {', 'if copies == 4 && bz2_path.ends_with("wikidata.bz2") && !route.starts_with("vec") {')
    swap(driver, '} else if copies == 1 {', '} else if copies == 1 && bz2_path.ends_with("wikidata.bz2") && !route.starts_with("vec") {')
    arm = name.removesuffix("_diag")
    if name.endswith("_diag"):
        swap(op, "if self.tour.try_walk(", '''eprintln!("arena {m} {} {} {bits}", self.edges.len(), self.edges.capacity());
        if self.tour.try_walk(''')
        swap(tour, "let phase1 = self.run_out_u16_v2(", '''let start = std::time::Instant::now();
        let phase1 = self.run_out_u16_v2(''')
        swap(tour, "let tape_bytes = num_pages", '''let ns1 = start.elapsed().as_nanos();
        let end = std::time::Instant::now();
        let tape_bytes = num_pages''')
        swap(tour, "if !ok {", '''eprintln!("tour {m} {ns1} {}", end.elapsed().as_nanos());
        if !ok {''')
    if arm != "stock":
        patch(arm, op, tour)
    base["build_rlib"].__globals__.update(BASE=folder, BIN=folder)
    opts = ["--cfg", 'feature="out-scratch-flat"']
    lib = base["build_rlib"](name, src, opts)
    base["link_bin"]("run", lib, driver, opts, lto=True)
    print(name, hashlib.sha256((folder / "run").read_bytes()).hexdigest())


if __name__ == "__main__":
    for item in sys.argv[1:]:
        build(item)
