"""Private Open overlays, no change to production."""

import io
import subprocess as sp
import sys
import tarfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
BASE = "31ab32cf0ac6f136b2aa90ac703267d72769889e"
POP = "32e013d9412914ed08934c1080d363468c0415e3"


def archive(ref, dest):
    with tarfile.open(
        fileobj=io.BytesIO(
            sp.check_output(["git", "-C", str(HERE.parents[2]), "archive", ref])
        )
    ) as t:
        t.extractall(dest, filter="data")


def once(text, old, new):
    assert text.count(old) == 1, (text.count(old), old)
    return text.replace(old, new)


def add_pop(src):
    import modifications as mods

    h = src / "open/endpoint/out_scratch_flat.rs"
    code = h.read_text()
    header = "    fn induced_out_scratch_flat_with<L: Links>"
    l = code.index(header)
    r = code.index("\n    }", l) + len("\n    }")
    m = code[l:r]
    i = m.index("        let mut e = FlatSliceElim::<L>")
    k = m.index("        // " + chr(96) + "hdr" + chr(96), i)
    body = """
        let (raw, _)=arena.split_at_mut(4*most);
        let (a,_)=raw.as_chunks_mut::<4>();
        let (x,j,t)=form_pop(strips_raw,image_order,n,a)?;
        stats.open_nodes=t;
        stats.spirals=false;
        let mut tape=tape;
        let x=reduce_pop(a,x,j,n,&mut tape,&mut stats.steps)?;
        assert_eq!(x,0); let head=(2*ns+2) as u32;
        let live_nodes_words=4*most;
"""
    m = once(m[:i] + body + m[k:], header, "    fn induced_pop").replace(
        "L::", "Narrow::"
    )
    m = once(m, "let mut id = Narrow::next(live, 0, 0);", "let mut id = head;")
    helper = (Path(mods.__file__).parent / "tails.rs").read_text()
    m = once(m, "Narrow::BOTTOM] + in_node", "Narrow::BOTTOM] - TAG + in_node")
    m = once(
        m, "id = Narrow::next(live, id, 0);", "id = live[id as usize * 4] & 65535;"
    )
    helper, m = mods.bridge(helper, m, once)
    code = code[:r] + "\n" + m + code[r:] + "\n" + helper
    code = once(
        code,
        "self.induced_out_scratch_flat_with::<Narrow>(ns, n, thin, stats, most, scratch_out)",
        "self.induced_pop(ns, n, thin, stats, most, scratch_out)",
    )
    h.write_text(code)


def stage(d, arm, opts):
    s = d / "src"
    archive(BASE + ":src", s)
    op = s / "open.rs"
    if arm != "stock":
        archive(
            BASE + ":research/composition-probes/open-first-pass-construction",
            d / "ofp",
        )
        sys.path.insert(0, str(d / "ofp"))
        import patches

        patches.patch_a5_flat_fused(s)
    if arm == "pop":
        archive(POP + ":research/composition-probes/terminal-pop", d / "pop")
        sys.path.insert(0, str(d / "pop"))
        add_pop(s)
    t = op.read_text()
    point = "        let mut cursors = if INDUCE {"
    tail = "        (stats, mark, bits)\n    }"
    if arm not in ("stock", "flat", "pop"):
        q = s / "open/outq.rs"
        z = q.read_text()
        z = once(z, "fn fill_fwd_overlap(", "pub(super) fn fill_fwd_overlap(")
        z = once(
            z, "    cuts: Vec<[u32; 256]>,", "    pub(super) cuts: Vec<[u32; 256]>,"
        )
        q.write_text(z)
        f = s / "open/endpoint/out_scratch_flat.rs"
        code = f.read_text()
        seal = code[
            code.rindex("                let (p, wlen) = tape.get(node_word);") :
        ]
        seal = seal[: seal.index("                bands.push(")]
        tmp = (HERE / "dual.rs").read_text()
        from variants import seal_final, variant

        tmp = variant(tmp, arm, once)
        tmp = once(tmp, "// INSERT-SEAL", seal_final(seal, arm, once))
        assert "unsafe" not in tmp
        f.write_text(code + "\n" + tmp)
        t = once(
            t,
            point,
            """
        if INDUCE && QUEUE && heads.flat {
            let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
            let (queue, scratch) = out.split_at_mut(heads.free_offset(STRIDE));
            if self.discharge(ns,n,m,bits,&thin,&mut stats,heads,queue,scratch).is_some(){
                // EARLY-SUCCESS
                return (stats, mark, bits);
            }
            self.bands.clear();
            self.spelling.clear();
            stats.steps=0;
            stats.open_nodes=0;
        }
"""
            + point,
        )
    if "meter" in opts:
        before = "        self.bands.clear();\n        self.spelling.clear();\n        if INDUCE"
        t = once(t, before, "        let clock=std::time::Instant::now();\n" + before)
        fmt = 'eprintln!("b {} {} {} {} {} {} {} {}", n, m, ns, stats.open_nodes, stats.steps, stats.bands, DISCHARGE, clock.elapsed().as_nanos());'
        t = once(t, tail, "        " + fmt.replace("DISCHARGE", "0") + "\n" + tail)
        t = t.replace("// EARLY-SUCCESS", fmt.replace("DISCHARGE", "1"))
    if "check" in opts:
        t += (HERE / "canonical.rs").read_text()
        key = "fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {"
        t = once(t, key, key + "canonical(self,n,m,mark,bits);")
    op.write_text(t)
    lib = s / "lib.rs"
    if "trial" in opts:
        return
    flags = [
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
    ]
    if "meter" in opts or "check" in opts:
        with lib.open("a") as f:
            f.write("""
fn main(){
    let v=std::env::args().collect::<Vec<_>>();
    let src=std::fs::read(&v[1]).unwrap();
    let raw=std::fs::read(&v[2]).unwrap();
    assert!(decode(&src).unwrap()==raw);
}
""")
        flags += ["-o", "probe"]
    else:
        flags += ["--crate-type", "rlib"]
    sp.run(flags + ["src/lib.rs"], cwd=d, check=True)


if __name__ == "__main__":
    stage(Path(sys.argv[1]).resolve(), sys.argv[2], sys.argv[3:])
