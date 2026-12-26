"""F2 observer. Preserve the original identifiers of edited visits, train only."""
from census import instrument
from control import TRAIN
from lab import FLAGS, HOME, RAW, WIKI, append, build, digest, edit, run

AUX = r"""
thread_local! {
    static ORIGINALS: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn observing() -> bool {
    EVENTS.with(|e| e.borrow().is_some())
}

pub(crate) fn keep(originals: Vec<u32>) {
    ORIGINALS.with(|orig| orig.replace(originals));
}

pub(crate) fn save(file: std::path::PathBuf) {
    let words = ORIGINALS.with(|orig| orig.take());
    let bytes: Vec<u8> = words.iter().flat_map(|x| x.to_le_bytes()).collect();
    std::fs::write(file, bytes).unwrap();
}
"""
AT_CAPTURE = r"""
        if crate::sq::observing() {
            let mut v = vec![o.bands.len() as u32];
            for (i, &(x, e)) in o.rle_meta.revert.iter().enumerate() {
                let updated = o.edges[x];
                assert_eq!((updated >> bits) as usize, codes + i);
                assert_eq!((updated ^ e) & ((1u32 << bits) - 1), 0);
                assert!(((e >> bits) as usize) < codes);
                v.push(e >> bits);
            }
            assert_eq!(v.len(), 1 + self.widths.len() - codes);
            crate::sq::keep(v);
        }"""


def main():
    src = HOME / "census"
    instrument(src)
    append(src / "src/sq.rs", AUX)
    edit(src / "src/open/out_tail_tour/program.rs", "        self.len = end;",
         "        self.len = end;" + AT_CAPTURE)
    edit(src / "src/placed/contiguous.rs", '            row.insert("open", open);',
         f'            if open <= {TRAIN} {{ sq::save(dir.join(format!("{{open:04}}.ids"))); }}\n'
         '            row.insert("open", open);')
    stream = HOME / "wikidata.bz2"
    raw = stream.with_suffix(".raw")
    assert digest(stream) == WIKI and digest(raw) == RAW
    for layout in FLAGS:
        exe = build(src, "sq_census", layout)
        folder = HOME / f"preedit-{layout}"
        folder.mkdir(exist_ok=True)
        run(exe, stream, raw, folder)
        ref = HOME / f"trace-wikidata-{layout}"
        for path in ref.iterdir():
            assert path.read_bytes() == (folder / path.name).read_bytes()
        print(layout, digest(exe), digest(folder / "rows.tsv"), flush=True)
    for i in range(1, TRAIN + 1):
        d, j = [(HOME / f"preedit-{layout}/{i:04}.ids").read_bytes() for layout in FLAGS]
        assert d == j


if __name__ == "__main__":
    main()
