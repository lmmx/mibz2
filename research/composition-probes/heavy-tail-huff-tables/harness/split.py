import re, shutil, os

# tabl: block-level dispatch, inline long codes in both loops; tabw: only in the wide loop
for arm in ("tabl", "tabw"):
    shutil.rmtree(f"src/{arm}", ignore_errors=True)
    shutil.copytree("src/tab", f"src/{arm}")
    p = f"src/{arm}/huff.rs"
    s = open(p).read()
    s = s.replace(
        """        if self.bits == WIDE_BITS {
            self.decode_run_w""",
        """        if ANY && self.bits == WIDE_BITS {
            self.decode_run_w""",
        1,
    ).replace("fn decode_run<S: SymSink>", "fn decode_run<const ANY: bool, S: SymSink>", 1)
    if arm == "tabw":
        s = (
            s.replace(
                """            self.decode_run_w::<LUT_BITS, S>(""",
                """            self.decode_run_w::<LUT_BITS, ANY, S>(""",
            )
            .replace(
                "self.decode_run_w::<WIDE_BITS, S>(", "self.decode_run_w::<WIDE_BITS, true, S>("
            )
            .replace(
                "fn decode_run_w<const W: u32, S: SymSink>",
                "fn decode_run_w<const W: u32, const INL: bool, S: SymSink>",
            )
        )
        assert s.count("if (e & SUB_PTR) != 0 {\n                        r.refill") == 1
        s = s.replace(
            "if (e & SUB_PTR) != 0 {\n                        r.refill",
            "if INL && (e & SUB_PTR) != 0 {\n                        r.refill",
        )
    open(p, "w").write(s)
    p = f"src/{arm}/block.rs"
    s = open(p).read()
    s = s.replace(
        "fn decode_runs_inner<S: SymSink>",
        "#[inline(always)]\nfn decode_runs_inner<const ANY: bool, S: SymSink>",
        1,
    ).replace("t.decode_run(", "t.decode_run::<ANY, S>(")
    i = s.find("/// Block-level BMI2 spec")
    j = s.find("fn decode_runs<S: SymSink>(")
    mid = (
        s[i:j]
        .replace("decode_runs_inner(", "decode_runs_inner::<ANY, S>(")
        .replace("bmi2<S: SymSink>", "bmi2<const ANY: bool, S: SymSink>")
        .replace("scalar<S: SymSink>", "scalar<const ANY: bool, S: SymSink>")
    )
    e = s.find("/// `LOW_MASK[j]`", j)
    top = s[j:e]
    k = top.find("    #[cfg(target_arch")
    top = (
        top[:k]
        + "    if runs.iter().any(|&(g, _)| tables[g as usize].wide()) {\n        return decode_runs_at::<true, S>(tables, runs, r, data, chunk, patches, syms);\n    }\n    decode_runs_at::<false, S>(tables, runs, r, data, chunk, patches, syms)\n}\n\n"
        + top.replace(
            "fn decode_runs<S: SymSink>", "fn decode_runs_at<const ANY: bool, S: SymSink>"
        )
        .replace("decode_runs_bmi2(", "decode_runs_bmi2::<ANY, S>(")
        .replace("decode_runs_scalar(", "decode_runs_scalar::<ANY, S>(")
    )
    s = s[:i] + mid + top + s[e:]
    open(p, "w").write(s)
    p = f"src/{arm}/huff.rs"
    s = open(p).read()
    s = s.replace(
        "    /// Every field equal, bit for bit",
        "    #[inline(always)]\n    pub(crate) fn wide(&self) -> bool { self.bits == WIDE_BITS }\n    /// Every field equal, bit for bit",
        1,
    )
    open(p, "w").write(s)
p = "src/bin/ab.rs"
s = open(p).read()
if "mod tabl;" not in s:
    s = s.replace(
        "mod tab;", 'mod tab;#[path="../tabl/mod.rs"]mod tabl;#[path="../tabw/mod.rs"]mod tabw;', 1
    ).replace("arm!(b11),arm!(tab)", "arm!(tab),arm!(tabl),arm!(tabw)")
    s = (
        s.replace('#[path="../b11/mod.rs"]mod b11;', "")
        .replace("arm!(b11),", "")
        .replace(
            "tab::huff::TH.store(t.parse().unwrap(),std::sync::atomic::Ordering::Relaxed)",
            "{let v=t.parse().unwrap();tab::huff::TH.store(v,std::sync::atomic::Ordering::Relaxed);tabl::huff::TH.store(v,std::sync::atomic::Ordering::Relaxed);tabw::huff::TH.store(v,std::sync::atomic::Ordering::Relaxed)}",
        )
    )
    open(p, "w").write(s)
