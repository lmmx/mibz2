"""Read-only census on a disposable copy of the default decoder."""

import argparse
from lab import BASE, CARGO_FILES, FLAGS, HERE, HOME, RAW, WIKI, append, build, digest, edit, run, unpack


def instrument(src):
    unpack(src, BASE, *CARGO_FILES)
    root = src / "src"
    program = root / "open/out_tail_tour/program.rs"
    contig = root / "placed/contiguous.rs"
    flags = root / "open/interval_rle.rs"
    page = root / "open/out_tail_tour.rs"
    # All changes are to safe call sites or separate observers. Do not enter
    # the vector copier, or infer successful visits from the initial bands.
    edit(contig, "if let Some(n) = runs::ranks::try_front(",
         'crate::sq::inc("front_tries", 1);\n                if let Some(n) = runs::ranks::try_front(')
    edit(contig, "                            self.syms = b.syms;",
         '                            crate::sq::inc("front_accepts", 1);\n'
         "                            self.syms = b.syms;")
    edit(program, "        self.len = end;", """        self.len = end;
        crate::sq::inc("raw_words", codes);
        crate::sq::inc("retained", m);
        crate::sq::inc("rle_input", n);
        crate::sq::inc("seal_long_bytes", spelled);
        crate::sq::inc("hits", o.rle_meta.hits.len());
        crate::sq::inc("aa_bands", o.rle_meta.aa_bands.len());
        crate::sq::inc("suffix_bands", o.rle_meta.suffix_bands.len());
        crate::sq::inc("interior_bands", o.rle_meta.interior_bands.len());
        crate::sq::inc("edit_words", self.widths.len() - codes);
        crate::sq::inc("edit_tape_bytes", self.long.len() - spelled);
        crate::sq::inc("bits", bits as usize);""")
    edit(flags, "    let limit = len - 17;", """    crate::sq::inc("scan_long", 1);
    crate::sq::inc("scan_bytes", len);
    let limit = len - 17;""")
    edit(flags, "    let check16 = |slice: &[u8]| -> bool {",
         '    let check16 = |slice: &[u8]| -> bool {\n        crate::sq::inc("scan_windows", 1);')
    edit(flags, "    debug_assert!((5..=16).contains(&len));",
         '    crate::sq::inc("scan_short", 1);\n    debug_assert!((5..=16).contains(&len));')
    edit(flags, "                let end = w.len() - 4;",
         '                crate::sq::inc("interior_recheck_bytes", w.len());\n'
         '                let end = w.len() - 4;')
    edit(page, "                    let bytes = long_word(&slots[w], long);\n"
               "                    dst.get_mut(ld..ld + bytes.len())?.copy_from_slice(bytes);",
         '                    crate::sq::inc("checked_long", 1);\n'
         '                    let bytes = long_word(&slots[w], long);\n'
         '                    dst.get_mut(ld..ld + bytes.len())?.copy_from_slice(bytes);')
    edit(page, "    for pair in page[wi * 2..].chunks_exact(2) {",
         '    for pair in page[wi * 2..].chunks_exact(2) {\n'
         '        crate::sq::inc("checked_suffix", 1);')
    edit(page, """        let bytes = if len == LONG {
            long_word(&slots[w], long)
        } else {
            &slots[w][..usize::from(len)]
        };
        dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);""",
         """        let bytes = if len == LONG {
            crate::sq::inc("checked_long", 1);
            long_word(&slots[w], long)
        } else {
            &slots[w][..usize::from(len)]
        };
        dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);""")
    edit(program, "                    sum = crc::update_with(sum, &dst[at..d], k);",
         "                    crate::sq::fold(d-at, k);\n"
         "                    sum = crc::update_with(sum, &dst[at..d], k);")
    edit(program, "        sum = crc::update_with(sum, &dst[at..d], k);\n        (d == self.len)",
         "        crate::sq::fold(d-at, k);\n"
         "        sum = crc::update_with(sum, &dst[at..d], k);\n        (d == self.len)")
    append(program, (HERE / "trace.rs").read_text())
    append(contig, (HERE / "drive.rs").read_text())
    append(root / "lib.rs", "pub(crate) mod sq;")
    (root / "sq.rs").write_text((HERE / "stats.rs").read_text())
    (src / "examples/sq_census.rs").write_text(
        "#![forbid(unsafe_code)]\nfn main() { mibz2::placed::contiguous::sq_census() }\n")


def census(corpus="wikidata", layouts=tuple(FLAGS)):
    src = HOME / "census"
    stream = HOME / (corpus + ".bz2")
    raw = stream.with_suffix(".raw")
    if corpus == "wikidata":
        assert digest(stream) == WIKI and digest(raw) == RAW
    instrument(src)
    for layout in layouts:
        exe = build(src, "sq_census", layout)
        trace = HOME / f"trace-{corpus}-{layout}"
        trace.mkdir(exist_ok=True)
        run(exe, stream, raw, trace)
        print(layout, digest(exe), digest(trace / "rows.tsv"), flush=True)
    for layout in layouts[1:]:
        a = HOME / f"trace-{corpus}-{layouts[0]}"
        b = HOME / f"trace-{corpus}-{layout}"
        assert {f.name for f in a.iterdir()} == {f.name for f in b.iterdir()}
        for path in sorted(a.iterdir()):
            assert path.read_bytes() == (b / path.name).read_bytes(), path


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--corpus", default="wikidata")
    p.add_argument("--layout", choices=FLAGS, action="append")
    args = p.parse_args()
    census(args.corpus, args.layout or tuple(FLAGS))
