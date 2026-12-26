"""H10. Keep the old decoder in full. Reuse its seal verbatim."""
from pathlib import Path
from e7 import OSF, replace

HERE = Path(__file__).resolve().parent
HINTS = OSF[:-3]+"/hints.rs"


def seal(source):
    start = source.index("        begin_inline_reset(if n >= 65_536",
                         source.index("    fn induced_out_scratch_flat_with"))
    end = source.index("        Some(cursors)\n    }", start)
    text = source[start:end] + "        Some(cursors)\n    }\n}\n"
    assert "unsafe" not in text
    return text


def check(src, change, original):
    path = "src/open.rs"
    table = "src/open/interval_rle.rs"
    change(src, table, "pub(crate) struct RleMeta {", "#[derive(Clone)]\npub(crate) struct RleMeta {")
    for name in ["AaBand","SuffixBand","InteriorBand"]:
        old = f"pub(crate) struct {name} {{"
        change(src,table,old,"#[derive(PartialEq, Eq)]\n"+old)
    with (src/path).open("a") as f:
        f.write("\n#[cfg(all(feature = \"front-ranks\", target_arch = \"x86_64\"))]\n"
                "#[forbid(unsafe_code)]\nimpl Kernel {\n"+
                replace(original, "fn construct_ranks(", "fn reference_ranks(")+"}\n")
        f.write((HERE/"h10_check.rs").read_text())
    call = "        let built = self.open.construct_ranks(ranks, work, k.avx2);"
    change(src,path,call,"""        let mut old = Kernel::default();
        old.rle_meta.enabled = true;
        let plain = old.reference_ranks(ranks, &mut work.to_vec(), k.avx2);
""" + call + """
        assert_eq!(plain.is_some(), built.is_some());
        if let (Some((s, a, b)), Some((t, c, d))) = (&plain, &built) {
            assert_eq!((s.n, s.retained, a, b), (t.n, t.retained, c, d));
            self.open.check_hints(old, n, s.retained, *a, *b);
        }""")


def apply(src, change, mode):
    path = "src/open.rs"
    text = (src/path).read_text()
    start = text.index("    fn construct_ranks(")
    original = text[start:text.index("\n    }\n",start)+7]
    change(src,path,"        self.edges[..3 * ns].copy_from_slice(&r.strips);\n","")
    old = """        let cursors = self.induced_rank_edges(
            ns,
            n as u32,
            m,
            &r.thin.0,
            &r.thick.0,
            &mut stats,
            &mut out[tape..],
        )?;"""
    new = """        let cursors = if let Some(order) = self.induced_hints(
            &r.strips, n as u32, m, &r.thin.0, &r.thick.0, &mut stats, &mut out[tape..],
        ) {
            order
        } else {
            self.edges[..3 * ns].copy_from_slice(&r.strips);
            self.induced_rank_edges(
                ns, n as u32, m, &r.thin.0, &r.thick.0, &mut stats, &mut out[tape..],
            )?
        };"""
    change(src,path,old,new)
    change(src, OSF[:-3]+"/retained.rs", "    fn before(&mut self,",
           "    pub(super) fn before(&mut self,")
    entry = (HERE/"h10_entry.rs").read_text()
    hints = (HERE/"h10.rs").read_text()
    if mode == "census":
        check(src,change,original)
        entry = replace(entry,"// ENTRY CHECK","assert!(e.narrow_sound());")
        hints = replace(hints,"    let mut visited = 0;", """    let mut visited = 0;
    let (mut paths, mut long, mut longest) = (0, 0, 0);""")
        hints = replace(hints,"// ROOT EVENT","""paths += 1;
            long += usize::from(size > 8);
            longest = longest.max(size);""")
        hints = replace(hints,"    Some((last + 1, span, widest))", """    eprintln!("H10 {ns} {n} {m} {} {} {} {widest} {long} {longest}",
              ns - paths, n - span, tape.stop - 256);
    Some((last + 1, span, widest))""")
        entry = replace(entry, "        e.assign_bottom(m);",
                        '        eprintln!("SEALED {}", e.tape.stop);\n        e.assign_bottom(m);')
    if mode == "sim":
        old = "    pub(in crate::open) fn induced_hints("
        entry = replace(entry,old,"    #[inline(never)]\n"+old)
        hints = replace(hints,"#[inline(always)]\npub(super) fn build_hints(",
                        "#[inline(never)]\npub(super) fn build_hints(")
    file = src/OSF
    text = file.read_text()
    file.write_text(text + entry + seal(text))
    (src/HINTS).write_text(hints)


def compare_cover(src, change, mode):
    assert mode == "census"
    apply(src, change, mode)
    change(src, "src/open.rs", """        assert_eq!(x.aa_band_starts, y.aa_band_starts);
        assert_eq!(x.aa_bands, y.aa_bands);
""", (HERE/"h10_aa.rs").read_text())


def cover(src, change, append):
    text = (HERE/"e7_tests.rs").read_text()
    begin = text[:text.index("        fn compare(")] + "    }\n"
    begin = replace(begin,"mod dual_arrival_tests","mod exact_hint_tests")
    begin = replace(begin,"self.strips.len() < 615 || self.m < 20 * (self.strips.len() / 3) as u32 + 20",
                    "self.strips.len() < 3 * 683")
    end = text[text.index("    #[test]"):text.index("        let events = slots::EVENTS")]
    end = replace(end,"let mut small = 0;", "let (mut small, mut direct) = (0, 0);")
    end = replace(end,"assert!(ex.compare(&mut stock, &mut test, &mut work, true, false));",
                  """let (ok, used) = ex.compare(&mut stock, &mut test, &mut work, true, false);
                        assert!(ok);
                        direct += usize::from(used);""")
    end = replace(end,"            if ex.compare(", "            let (ok,used) = ex.compare(")
    end = replace(end,"            ) {\n                accepted += 1;",
                  "            );\n            uses += usize::from(used);\n            if ok {\n                accepted += 1;")
    end = replace(end, "let mut seed =", """eprintln!("small {small}, direct {direct}");
        let mut uses = 0;
        let mut seed =""")
    end = replace(end,"                width <= 32768\n","                (true, width <= 32768)\n")
    with (src/OSF).open("a") as f:
        f.write(begin + (HERE/"h10_tests.rs").read_text() + end + """
        eprintln!("mixed {accepted} accepted, {uses} direct, {longs} long, {declined} declined, six widths");
    }
}
""")
    change(src,OSF,"// ENTRY CHECK","assert!(e.narrow_sound());")
    append(src,HINTS,"h10_path_tests.rs")
