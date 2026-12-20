"""Compare one of the two frozen designs at the control pin, outside the checkout."""

from pathlib import Path
import argparse
import bz2
import hashlib
import os
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from stage import export, ROOT, FEATURES  # noqa: E402
from units.run import FLAGS, OUT  # noqa: E402
from census import DIGEST  # noqa: E402

SPLIT = "pub(crate) fn try_run_split_with_settle("
WALK = "match self.tour.try_walk_settle("
ASSIGN = "e.assign_bottom(stats.retained as u32);"
SEAL = "bands.push(Band::new(k + width, dst, code));"
FLAT = "let mut e = FlatSliceElim"
ISSUE = "let mut id = L::next(live, 0, 0);"
CLOCK = "let started=std::time::Instant::now();"
STOP = "crate::panel::add({},started.elapsed().as_nanos() as u64);"
CAPTURE = """
    crate::panel::capture(mark,bits,&self.lens,&self.inline16,&self.spelling,
       &self.edges[..m as usize],CHANGED);
"""


def edit(file, before, after, *, start="", stop="", count=1):
    """Fail closed if a hook is ambiguous or missing in the pinned input."""
    text = file.read_text()
    i = text.index(start)
    j = text.index(stop, i) if stop else len(text)
    assert text[i:j].count(before) == count, (file, before)
    file.write_text(text[:i] + text[i:j].replace(before, after) + text[j:])


def width(src, kernel):
    """Move classification and epoch splitting into the producer of the bands."""
    q = src / "open/flatq.rs"
    f = src / "open/endpoint/out_scratch_flat.rs"
    o = src / "open.rs"
    (src / "open/flatq").mkdir(exist_ok=True)
    shutil.copyfile(HERE / "width.rs", src / "open/flatq/width.rs")
    edit(
        q,
        "pub(super) struct FlatQ16 {",
        "mod width;\npub(super) struct FlatQ16 {\n    pub(super) widths:width::Widths,",
    )
    edit(q, "used_bytes: 0,", "used_bytes: 0, widths:width::Widths::default(),")
    key = "let collect_aa = rle_meta.enabled && rle_meta.valid && !wide;"
    edit(
        q,
        key,
        "if fq.widths.active { fq.widths.wire(out,edges);return; }\n" + key,
        start="unsafe fn wire_fwd_flatq_u16_avx2(",
    )
    edit(f, "fn induced_out_scratch_flat(", "fn induced_out_scratch_flat<const WIDTH:bool>(")
    edit(
        f,
        "fn induced_out_scratch_flat_with<L: Links>(",
        "fn induced_out_scratch_flat_with<L: Links,const WIDTH:bool>(",
    )
    for links in ["Narrow", "Wide"]:
        key = f"self.induced_out_scratch_flat_with::<{links}>"
        edit(f, key, key[:-1] + ", WIDTH>")
    key = "self.induced_inline_short(ns, n, thin, stats)"
    edit(
        f, key, "self.flatq.begin_tickets(false);" + key, start="fn induced_out_scratch_flat<const"
    )
    key = "let Kernel {"
    edit(f, key, key + " flatq,", start="fn induced_out_scratch_flat_with<L: Links,const")
    edit(
        f,
        ISSUE,
        """flatq.begin_tickets(WIDTH);
        let packed_bits=(u32::BITS - (stats.retained as u32 - 1).leading_zeros()).max(1);
        """
        + ISSUE,
        start=FLAT,
    )
    key = "let end = k + thin[a];"
    edit(f, key, key + "\n let mut slot = flatq.first_slot(a);", start=FLAT)
    edit(
        f,
        SEAL,
        "if WIDTH {flatq.issue(&mut slot,a,dst,width,code<<packed_bits);} else {" + SEAL + "}",
        start=FLAT,
    )
    edit(
        o, "return self.induced_out_scratch_flat(", "return self.induced_out_scratch_flat::<false>("
    )
    key = "let cursors = self.induced_out_scratch_flat("
    text = o.read_text()
    i = text.index(key, text.index(SPLIT))
    orig = text[i + len("let cursors = ") : text.index(";", i)]
    yes = orig.replace("_flat(", "_flat::<true>(")
    no = orig.replace("_flat(", "_flat::<false>(")
    edit(
        o,
        "let cursors = " + orig,
        "let cursors = if crate::panel::selected() && !self.rle_meta.enabled {"
        + yes
        + "} else {"
        + no
        + "}",
        start=SPLIT,
    )
    key = "let xor = !lanes::fits(wide, self.lens.len(), m, bits);"
    edit(
        o,
        key,
        key
        + """
        // Reject to SplitRuns materialization before using truncated packed codes.
        if self.flatq.widths.active && (wide || xor) { return None; }
        """,
        start=SPLIT,
    )
    if kernel:
        edit(f, ASSIGN, CLOCK + ASSIGN, start=FLAT)
        edit(
            f,
            "Some(cursors)",
            STOP.format(0) + "Some(cursors)",
            start=FLAT,
            stop="struct FlatSliceElim",
        )
        key = "let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);"
        edit(o, key, CLOCK + key, start=SPLIT, stop=WALK)
    report = """
    if crate::panel::checking() && self.flatq.widths.active {
       crate::panel::ledger(self.flatq.widths.ledger());
    }
    """ + CAPTURE.replace("CHANGED", "self.flatq.widths.active")
    edit(o, WALK, (STOP.format(1) if kernel else "") + report + WALK, start=SPLIT)
    return ["small", "medium", "large"]


def interior(src, kernel):
    """Issue clean interior grants at LONG visits and mask only equality comparisons."""
    f = src / "open/endpoint/out_scratch_flat.rs"
    o = src / "open.rs"
    t = src / "open/out_tail_tour.rs"
    c = src / "crc.rs"
    shutil.copyfile(HERE / "interior.rs", src / "interior.rs")
    with (src / "lib.rs").open("a") as out:
        out.write("\nmod interior;\n")
    edit(src / "panel.rs", "CHECK.set(false);", "crate::interior::report(); CHECK.set(false);")
    key = "let cursors = self.induced_out_scratch_flat("
    edit(o, key, "let _guard=crate::interior::scope();" + key, start=SPLIT)
    edit(o, WALK, CAPTURE.replace("CHANGED", "crate::interior::active()") + WALK, start=SPLIT)
    edit(f, ASSIGN, (CLOCK if kernel else "") + "crate::interior::begin();" + ASSIGN, start=FLAT)
    key = "let suff = long_flags & 7;"
    text = f.read_text()
    i = text.rindex("if collect_meta {", text.index(FLAT), text.index(key, text.index(FLAT)))
    f.write_text(
        text[:i]
        + """
        crate::interior::certify(code,super::super::long_word(&inline16[code as usize],spelling));
        """
        + text[i:]
    )
    if kernel:
        edit(
            f,
            "Some(cursors)",
            STOP.format(0) + "Some(cursors)",
            start=FLAT,
            stop="struct FlatSliceElim",
        )
        key = "let mut st = PageSettlement::<FUSED>::new(k, rle_runs);"
        edit(t, key, CLOCK + key, start="fn try_walk_direct_settle")
        key = "match self.spell_direct_settle("
        edit(t, key, "let delivered = self.spell_direct_settle(", start="fn try_walk_direct_settle")
        key = ") {\n            Some(crc) => SettleOutcome::Finished(crc),"
        edit(
            t,
            key,
            ");"
            + STOP.format(1)
            + "match delivered {\n Some(crc) => SettleOutcome::Finished(crc),",
            start="fn try_walk_direct_settle",
        )

    # Count only completed copies, including both checked tails after evacuation.
    key = "if AVX2 {"
    edit(
        t,
        key,
        "crate::interior::visit(w,ld,end);" + key,
        start="unsafe fn spell_inline_long_body",
        stop="unsafe fn spell_inline_long_avx2",
    )
    key = "copy_long_slice(&mut out[ld..end], value);"
    for start, end, n in [
        ("fn spell_direct_settle", "fn run_out_u16_v2_fast", 2),
        ("fn spell_evac_u16_settle", "", 1),
    ]:
        edit(t, key, "crate::interior::visit(w,ld,end);" + key, start=start, stop=end, count=n)
    for name, var in [("val", "cw"), ("value", "w")]:
        key = f"copy_long_slice(&mut out[d..d + {name}.len()], {name});"
        edit(
            t,
            key,
            f"crate::interior::visit({var},d,d+{name}.len());" + key,
            start="fn spell_evac_u16_settle",
        )
    for key in ["self.at = *d - carry_default;", "self.at = *d - carry;"]:
        edit(t, key, key + "crate::interior::committed(self.at);")
    key = "return unsafe { clmul_update_clean_rle1_avx2(s, data) };"
    edit(
        c,
        key,
        """
        let calc = if crate::interior::active() {
            clmul_update_clean_rle1_avx2::<true>
        } else {
            clmul_update_clean_rle1_avx2::<false>
        };
        return crate::interior::with_groups(|groups| unsafe { calc(s,data,groups) });
        """,
    )
    key = "unsafe fn clmul_update_clean_rle1_avx2(state: u32, data: &[u8])"
    edit(
        c,
        key,
        "unsafe fn clmul_update_clean_rle1_avx2<const CLEAN:bool>(state: u32, data: &[u8],groups:&[u8])",
    )
    text = c.read_text()
    i = text.index("for b in 1..blocks {", text.index("unsafe fn clmul_update_clean_rle1_avx2"))
    j = text.index("let y0s =", i)
    k = text.index("x0 = fold(", j)
    load = "let y1 = _mm256_loadu_si256(q.add(32) as *const __m256i);"
    assert text[j:k].count(load) == 1
    c.write_text(
        text[:j]
        + load
        + """
        if CLEAN && crate::interior::skip(groups,b,data) {
            // Any four equal bytes crossing into or out of this group would
            // lie within the certified word. Fold the same CRC registers.
            prev_top2 = 0;
        } else {
        """
        + text[j:k].replace(load, "")
        + "}\n"
        + text[k:]
    )
    return ["long_bands", "dictionary_bytes", "tickets"]


def prepare(work, key, kernel):
    """Generate one disposable executable with a single paired runtime selector."""
    src = export(work)
    shutil.copyfile(OUT / "counts.tsv", src / "counts.tsv")
    shutil.copyfile(HERE / "panel.rs", src / "panel.rs")
    with (src / "lib.rs").open("a") as f:
        f.write("\npub mod panel;\n")
    fields = {"W1": width, "R1": interior}[key](src, kernel)
    edit(
        src / "open.rs",
        "SettleOutcome::Finished(crc) => Some(Ok(crc)),",
        "SettleOutcome::Finished(crc) => {crate::panel::finished(); Some(Ok(crc))},",
        start=SPLIT,
    )
    (src / "bin/panel.rs").write_text(
        """
fn main() {
    let mut args=std::env::args().skip(1);
    let input=std::fs::read(args.next().unwrap()).unwrap();
    let gold=std::fs::read(args.next().unwrap()).unwrap();
    mibz2::panel::run(&input,&gold,FIELDS,KERNEL)
}
""".replace("FIELDS", str(fields).replace("'", '"')).replace("KERNEL", str(kernel).lower())
    )


def ablate(src):
    """Measure incremental training costs on the R1 code with the same clocks."""
    panel = src / "panel.rs"
    text = panel.read_text()
    j = text.index("    let mut arms = [Arm::default()")
    panel.write_text(
        text[:j]
        + "    assert!(kernel); train(blocks,reference,k);\n}\n"
        + (HERE / "ablate.rs").read_text().split("\n", 1)[1]
    )
    key = "if active() {"
    edit(
        src / "interior.rs",
        key,
        "if active() && crate::panel::level()>=2 {",
        start="pub(crate) fn visit(",
        stop="pub(crate) fn committed",
    )
    edit(
        src / "interior.rs", "pub(crate) fn report()", "#[allow(dead_code)] pub(crate) fn report()"
    )
    key = "let calc = if crate::interior::active()"
    edit(src / "crc.rs", key, key + " && crate::panel::level()>=3")


def run(work, key, mode, cpu, build_only, check=None):
    """Compile both layouts, then measure each with a serial, pinned harness."""
    work = work.resolve()
    cwd = work / key / mode
    prepare(cwd, key, mode in ("kernel", "ablate"))
    if check:
        check(cwd / "src")
    if mode == "ablate":
        assert key == "R1"
        ablate(cwd / "src")
    assert subprocess.check_output(["rustc", "-V"], cwd=cwd, text=True).startswith("rustc 1.99.1 ")
    for build, flags in FLAGS.items():
        env = dict(os.environ, RUSTFLAGS=" ".join(flags), CARGO_TARGET_DIR=str(cwd / build))
        subprocess.run(
            [
                "cargo",
                "build",
                "--locked",
                "--offline",
                "--release",
                "--features",
                FEATURES,
                "--bin",
                "panel",
            ],
            env=env,
            cwd=cwd,
            check=True,
        )
    if build_only:
        return
    corpus = ROOT / "corpora/wikidata.bz2"
    raw = corpus.read_bytes()
    assert hashlib.sha256(raw).hexdigest() == DIGEST
    gold = work / "reference.raw"
    if not gold.exists():
        gold.write_bytes(bz2.decompress(raw))
    assert gold.read_bytes() == bz2.decompress(raw)
    for build in FLAGS:
        res = subprocess.run(
            ["taskset", "-c", str(cpu), cwd / build / "release/panel", corpus, gold],
            capture_output=True,
        )
        print(res.stderr.decode(), flush=True)
        res.check_returncode()
        if check:
            assert not res.stdout
            continue
        assert len(res.stdout.splitlines()) == (33 if mode == "ablate" else 91)
        prefix = OUT / f"{key}-{mode}-{build}"
        prefix.with_suffix(".tsv").write_bytes(res.stdout)
        prefix.with_suffix(".txt").write_bytes(res.stderr)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("work", type=Path)
    p.add_argument("key", choices=["W1", "R1"])
    p.add_argument("mode", choices=["kernel", "worker", "ablate"])
    p.add_argument("--cpu", type=int, required=True)
    p.add_argument("--build-only", action="store_true")
    a = p.parse_args()
    run(a.work, a.key, a.mode, a.cpu, a.build_only)
