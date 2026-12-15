import io
import subprocess as sp
import sys
import tarfile
from pathlib import Path

BASE = "6bbab5dd2bf0110eebe4934c55476c756906069b"
HERE = Path(__file__).resolve().parent


def one(s, a, b):
    assert s.count(a) == 1, (s.count(a), a)
    return s.replace(a, b)


def build(d, mode):
    src = d / "src"
    raw = sp.check_output(["git", "-C", str(HERE.parents[2]), "archive", BASE + ":src"])
    with tarfile.open(fileobj=io.BytesIO(raw)) as t:
        t.extractall(src, filter="data")
    b = src / "block.rs"
    text = b.read_text()
    if mode == "census":
        h = src / "huff.rs"
        h.write_text(
            one(
                h.read_text(),
                "    #[cfg(test)]\n    pub(crate) fn decode(&self,",
                "    pub(crate) fn decode(&self,",
            )
        )
        key = "    let mut lens = [0u8; MAX_ALPHA];\n    for g in 0..n_groups {"
        text = one(text, key, "    let mut lengths=[[0u8;258];6];\n" + key)
        key = "            scratch.tables[g].build_into(&lens[..alpha], build_pairs, build_triples);"
        text = one(
            text,
            key,
            key + "\n            lengths[g][..alpha].copy_from_slice(&lens[..alpha]);",
        )
        key = "    let eob = (alpha - 1) as u16;\n    Ok(ParsedHeader::Block {"
        text = one(
            text,
            key,
            "    observe(&lengths,alpha,&scratch.runs[..n_runs],r.bit_pos() as usize,data,&scratch.tables);\n"
            + key,
        )
        text += "\n" + (HERE / "census.rs").read_text()
        main = (HERE / "driver.rs").read_text()
    else:
        main = (HERE / "bench.rs").read_text()
        key = "    Ok((\n        CompactItem::Block(CompactSymbols {"
        text = one(text, key, "    crate::tap(&syms,r.bit_pos());\n" + key)
        if mode.endswith("r"):
            key = "    let data = br.parts().0;\n    let (res, r) = decode_runs("
            k = text.index(
                key, text.index("pub(crate) fn read_item_compact_with_scratch")
            )
            k = text.index("    let (res, r)", k)
            text = text[:k] + (HERE / "repeat.rs").read_text() + text[k:]
        if not mode.startswith("stock"):
            h = src / "huff.rs"
            x = h.read_text()
            x = one(
                x,
                "pub(crate) struct Huff {",
                "pub(crate) struct Huff {\n    jumps:[u64;ROWS], use_jump:bool,",
            )
            x = one(
                x,
                "            lut: [0; LUT_LEN],",
                "            jumps:[0;ROWS], use_jump:false,\n            lut: [0; LUT_LEN],",
            )
            body = (HERE / "boundary.rs").read_text()
            leader = (HERE / "run.rs").read_text()
            body = one(body, "const STEP:usize=5;", f"const STEP:usize={int(mode[0])};")
            body = one(
                body, "const PRIOR:usize=3;", f"const PRIOR:usize={int(mode[1])};"
            )
            if "x" in mode:
                body = (
                    body[: body.index("    #[inline(never)]")]
                    + (HERE / "compiler.rs").read_text()
                    + body[body.index("    #[inline(always)]\n    fn boundary_batch") :]
                )
            if "t" in mode:
                body = (
                    body[: body.index("    #[inline(always)]\n    fn boundary_batch")]
                    + (HERE / "close.rs").read_text()
                )
                leader = (HERE / "tail.rs").read_text()
            if "v" in mode:
                old = (HERE / "boundary.rs").read_text()
                old = old[
                    old.index("    #[inline(never)]") : old.index(
                        "    #[inline(always)]"
                    )
                ].replace("fn plan_boundaries", "fn verify_boundaries")
                body += "\nimpl Huff{\n" + old + "\n}\n"
            if "b" in mode:
                leader = ""

            key = "        r.refill(data);\n        if self.multi {"
            x = one(
                x,
                key,
                "        r.refill(data);\n" + leader + "\n        if self.multi {",
            )
            h.write_text(x + "\n" + body)
            key = "            scratch.tables[g].build_into(&lens[..alpha], build_pairs, build_triples);"
            text = one(
                text,
                key,
                key + "\n            scratch.tables[g].plan_boundaries(build_triples);",
            )
            if "b" in mode:
                text = one(
                    text,
                    "scratch.tables[g].plan_boundaries(build_triples);",
                    "scratch.tables[g].plan_boundaries(build_triples); std::hint::black_box(&scratch.tables[g]);",
                )
            if "v" in mode:
                key = "scratch.tables[g].plan_boundaries(build_triples);"
                text = one(
                    text,
                    key,
                    key
                    + """if build_triples {
                    scratch.tables[g].check_identity();
                }""",
                )
                with h.open("a") as f:
                    f.write("""impl Huff{pub(crate) fn check_identity(&mut self){
                        let this=self.jumps;
                        self.verify_boundaries(true);
                        for (i,(u,v)) in this.iter().zip(&self.jumps).enumerate(){assert_eq!(u,v,"key={i}");}
                    }}""")
            if "p" in mode:
                key = "scratch.tables[g].plan_boundaries(build_triples);"
                text = one(
                    text,
                    key,
                    key
                    + " if crate::PROVE.load(std::sync::atomic::Ordering::Relaxed){scratch.tables[g].prove_boundaries();}",
                )
                with h.open("a") as f:
                    f.write((HERE / "verify.rs").read_text())
        if "p" in mode:
            main += (
                (HERE / "adverse.rs").read_text()
                + """
static PROVE:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
"""
            )
            main = one(
                main,
                '        "dump"=>{',
                """        "prove"=>{
            PROVE.store(true,std::sync::atomic::Ordering::Relaxed);
            eprintln!("{:?}",bill(&data));
            STATS.with(|v|println!("books tests accepted deferred {:?}",v.get()));
        }
        "damage"=>{
            TRACE_COL.store(true,std::sync::atomic::Ordering::Relaxed);
            adversarial(&data);
        }
        "dump"=>{""",
            )
    b.write_text(text)
    with (src / "lib.rs").open("a") as w:
        w.write(main)
    sp.run(
        [
            "rustc",
            "--edition",
            "2021",
            "-C",
            "opt-level=3",
            "-C",
            "target-cpu=native",
            "-C",
            "codegen-units=1",
            "--cfg",
            'feature="out-scratch-flat"',
            "--cfg",
            'feature="pooled-division"',
            "--crate-name",
            "mibz2",
            "src/lib.rs",
            "-o",
            "probe",
        ],
        cwd=d,
        check=True,
    )


if __name__ == "__main__":
    build(Path(sys.argv[1]).resolve(), sys.argv[2])
