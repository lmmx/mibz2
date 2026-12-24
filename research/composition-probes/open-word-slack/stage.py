"""Only a target/ archive is edited. Keep the pinned decoder intact on disk."""

import json
import runpy
import sys
from pathlib import Path

work = Path(sys.argv[1])
src = work / "source/src"
phase = sys.argv[2]
spec = json.loads(Path("bench/wikidata.json").read_text())
spec["windows"] = spec["windows"][slice(6) if phase != "held" else slice(6, None)]
helper = runpy.run_path("research/foundations/checkpoint-20261213/src/corpus.py")
data = b"".join(helper["corpus"](spec, work))
(work / f"{phase}.bz2").write_bytes(data)
if phase == "held":
    helper["check"]((work / "train.bz2").read_bytes() + data, spec["corpus_sha256"])

path = src / "open/endpoint/out_scratch_flat.rs"
text = path.read_text()


def cut(start, end):
    i = text.index(start)
    return text[i : text.index(end, i)]


def splice(start, replacement):
    global text
    assert text.count(start) == 1, start
    text = text.replace(start, replacement)


if phase == "oracle":
    # The ordinary safe reference elimination sees the same initial nodes
    # as BM8. Inspect without mutating the actual production arena.
    loop = cut("    fn eliminate<const SPIRALS:", "    /// The elimination without spirals")
    loop = loop.replace("fn eliminate<", "fn replay<")
    call = "let word = self.tape.put(self.word(x), self.word(y));"
    assert loop.count(call) == 1
    loop = loop.replace(call, """
            let m = self.tape.get(self.word(x)).1;
            let n = self.tape.get(self.word(y)).1;
            if m > 0 && n > 0 {
                let bytes = |k: usize| if k <= 32 {32} else {32*(k/32 + 1)};
                count[0] += 1;
                count[1] += m+n;
                count[2] += bytes(m)+bytes(n);
                if m.max(n)>32 {
                    count[3] += 1;
                    let donor = if aw < bw {m} else if bw < aw {n} else {m.max(n)};
                    if donor>32 {
                        count[4] += 1;
                        count[5] += donor;
                        count[6] += bytes(donor);
                    }
                }
            }
            """ + call)
    loop = loop.replace("let (mut left", "let mut count=[0usize;7]; let (mut left")
    loop = loop.replace("(*remaining, *steps) = (left, taken);", """
        assert!(!self.tape.failed);
        println!("{} {} {} {} {} {} {} {}", count[0],count[1],count[2],count[3],
                 count[4],count[5],count[6],taken);
    """)
    splice("    fn eliminate_plain(", loop + "    fn eliminate_plain(")
    site = "                kernel_hit!(ElimBm8);"
    splice(site, site + """
                let mut a = self.a.to_vec();
                let mut v = self.tape.v.to_vec();
                let tape = FlatSlice::create(&mut v).unwrap();
                assert_eq!(self.tape.stop,256);
                let mut r = FlatSliceElim::<L>{a:&mut a,tape,nodes:self.nodes,
                    avx2:true,_links:std::marker::PhantomData};
                r.replay::<false>(remaining,steps);
    """)
    main = """fn main() {mibz2::decode(&std::fs::read(std::env::args().nth(1).unwrap()).unwrap()).unwrap();}"""
elif phase in ("train", "held"):
    here = Path(__file__).parent
    # Narrow register-chain control flow is common to V6b and BM8.
    i = text.index("    unsafe fn eliminate_narrow_bm8_avx2")
    loop = text[text.index("        let mut x = a.prev", i):text.index("        (self.tape.stop, self.tape.failed)", i)]
    begin = loop.index("            let word = if wx")
    end = loop.index("            if aw < bw", begin)
    loop = loop[:begin] + """            let word = join::<R,AUDIT>(&mut self.tape,wx,wy,aw,bw,c);
""" + loop[end:]
    loop = loop.replace("if x == y {", "if x == y { if AUDIT { c.closed+=1; }")
    loop = loop.replace("!failed","!self.tape.failed")
    for method in ("next","prev","set_next","set_prev"):
        loop = loop.replace(f"a.{method}(",f"L::{method}(self.a,")
    loop = loop.replace("a.", "self.").replace("step_out_of_range()", "super::step_out_of_range()")
    assert "unsafe" not in loop and "*mut" not in loop
    directory = path.with_suffix("")
    (directory / "splice.in").write_text("{ let (mut left,mut taken)=(*remaining,*steps);\n" + loop + "\n(*remaining,*steps)=(left,taken); }")
    (directory / "ends.rs").write_text((here / "ends.rs").read_text())
    (src / "study.rs").write_text((here / "driver.rs").read_text())
    with (src / "lib.rs").open("a") as f:
        f.write("\npub mod study;\n")
    # Instrument the enclosing safe constructor, outside the shipping raw loop.
    body = cut("    fn induced_out_scratch_flat_with<L:", "    /// Fused `elim -> seal")
    new = body.replace("        let tape = FlatSlice::create", """
        use crate::study::{ARM,BLOCKS,RETRIES};
        let tape = FlatSlice::create""")
    new = new.replace("        if spirals {", """
        let selected = !spirals && L::STRIDE==4 && L::BOTTOM==1 && e.avx2 && crate::Kernels::detect().avx2;
        let mask = if selected && ARM.get()!=0 {0x7fff_ffff} else {u32::MAX};
        if spirals {""",1)
    call = "                e.eliminate_plain(&mut remaining, &mut steps);"
    pos = new.rindex(call)
    new = new[:pos] + """
                if selected {
                    e.study(&mut remaining, &mut steps);
                    BLOCKS.set(BLOCKS.get()+1);
                    if e.tape.failed { RETRIES.set(RETRIES.get()+1); }
                } else {
                    e.eliminate_plain(&mut remaining, &mut steps);
                }""" + new[pos+len(call):]
    new = new.replace("tape.get(node_word);","tape.get(node_word & mask);")
    op = src / "open.rs"
    caller = op.read_text()
    before = "        let rank_cursors = if fused_rank_res.is_none() && try_rank {"
    after = "        stats.bands = self.bands.len();"
    assert caller.count(before) == 1
    caller = caller.replace(before, "        let started = std::time::Instant::now();\n" + before)
    at = caller.index(after, caller.index(before))
    caller = caller[:at] + """
        use crate::study::{ARM,NS};
        NS.set(NS.get()+started.elapsed().as_nanos());
        if ARM.get()==3 && INDUCE {
            println!("seal {} {} {} {} {} {}", self.bands.len(),self.lens.len(),self.spelling.len(),
                self.inline16.capacity(),self.spelling.capacity(),self.rle_meta.enabled as usize);
        }
""" + caller[at:]
    op.write_text(caller)
    splice(body,new)
    text += "\nmod ends;\n"
    main = "fn main() { mibz2::study::driver() }"
else:
    raise ValueError(phase)
path.write_text(text)
(src / "bin").mkdir(exist_ok=True)
(src / "bin/private.rs").write_text(main)
