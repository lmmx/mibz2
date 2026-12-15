"""Prepare checks across one compilation and alternate real kernels per block."""

import subprocess as sp
import sys
from pathlib import Path

from stage import BASE, HERE, POP, add_pop, archive, once
from variants import seal_final, variant


def meter(c, begin, end, anchors):
    i = c.index(begin)
    k = c.index(end, i)
    z = c[i:k]
    for a, s in zip("abcd", anchors):
        z = once(z, s, "let stamp_" + a + "=std::time::Instant::now();\n" + s)
    z += "crate::open::parts(stamp_a,stamp_b,stamp_c,stamp_d);\n"
    return c[:i] + z + c[k:]


def main(d, arms):
    src = d / "src"
    archive(BASE + ":src", src)
    for sub, ref, key in [
        ("ofp", BASE, "open-first-pass-construction"),
        ("pop", POP, "terminal-pop"),
    ]:
        archive(ref + ":research/composition-probes/" + key, d / sub)
        sys.path.insert(0, str(d / sub))
    import patches

    patches.patch_a5_flat_fused(src)
    add_pop(src)
    q = src / "open/outq.rs"
    z = once(q.read_text(), "fn fill_fwd_overlap(", "pub(super) fn fill_fwd_overlap(")
    q.write_text(
        once(z, "    cuts: Vec<[u32; 256]>,", "    pub(super) cuts: Vec<[u32; 256]>,")
    )
    f = src / "open/endpoint/out_scratch_flat.rs"
    c = f.read_text()
    seal = c[c.rindex("                let (p, wlen) = tape.get(node_word);") :]
    seal = seal[: seal.index("                bands.push(")].replace(
        "super::super::", "crate::open::"
    )
    c = meter(
        c,
        "fn induced_pop(",
        "        Some(cursors)",
        [
            "let tape = FlatSlice::create(scratch_out)?;",
            "let x=reduce_pop(",
            "a[x][0]&=MASK;",
            "let live_nodes_words=4*most;",
        ],
    )
    c = meter(
        c,
        "fn induced_out_scratch_flat_with<L: Links>",
        "        Some(cursors)",
        [
            "let tape = FlatSlice::create(scratch_out)?;",
            "let (mut remaining, mut steps) = (n, 0);",
            "e.assign_bottom(stats.retained as u32);",
            "let live_nodes_words = L::STRIDE",
        ],
    )
    c += """
impl Kernel{
    pub(in crate::open) fn paired(&mut self,who:usize,ns:usize,n:u32,thin:&[u32;256],stats:&mut Counts,tail:&mut [u8])->Option<[usize;256]>{
        let most=Self::nodes_most(ns);
        if who==0{self.induced_out_scratch_flat_with::<Narrow>(ns,n,thin,stats,most,tail)}
        else{self.induced_pop(ns,n,thin,stats,most,tail)}
    }
}
"""
    cases = ""
    for i, arm in enumerate(arms, 2):
        t = variant((HERE / "dual.rs").read_text(), arm, once)
        start = "stats.open_nodes=count;"
        release = (
            "let mut total=0u32;"
            if arm == "dual"
            else (
                "let spans=bands.len()/2;"
                if "let spans=bands.len()/2;" in t
                else "let spans=count-ties;"
            )
        )
        advance = (
            "for pair in bands.chunks_exact(2) {"
            if "for pair in bands.chunks_exact(2)" in t
            else "let mut total=0;"
        )
        if arm == "tickets":
            release = "stats.steps=steps;"
            advance = "let mut pos=0; while pos<bands.len(){"
        elif arm == "literals":
            release = "let spans=(bands.len()+literals.len())/2;"
            advance = "for lit in literals.chunks_exact(2){"
        t = meter(
            t,
            "pub(in crate::open) fn discharge(",
            "        Some(())",
            [
                "let mut tape=FlatSlice::create(scratch)?;",
                start,
                release,
                advance,
            ],
        )
        t = once(t, "// INSERT-SEAL", seal_final(seal, arm, once))
        method = "discharge_" + str(i)
        t = once(t, "fn discharge(", "fn " + method + "(")
        c += "\nmod z" + str(i) + "{use super::*;\n" + t + "\n}\n"
        cases += f"{i}=>self.{method}(ns,n,m,bits,thin,stats,heads,queue,tail),\n"
    f.write_text(c)
    op = src / "open.rs"
    p = op.read_text()
    key = "        let mut cursors = if INDUCE {"
    p = once(
        p,
        key,
        "        if INDUCE && QUEUE && heads.flat {self.contrast(ns,n,m,&thin,heads,out);}\n"
        + key,
    )
    p += "\n" + (HERE / "contrast.rs").read_text().replace(
        "N_ARMS", str(len(arms) + 2)
    ).replace("// CASES", cases)
    op.write_text(p)
    with (src / "lib.rs").open("a") as lib:
        lib.write("""
fn main(){
    let v=std::env::args().collect::<Vec<_>>();
    let src=std::fs::read(&v[1]).unwrap();
    assert!(decode(&src).unwrap()==std::fs::read(&v[2]).unwrap());
}
""")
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
    main(Path(sys.argv[1]).resolve(), sys.argv[2:])
