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
else:
    raise ValueError(phase)
path.write_text(text)
(src / "bin").mkdir(exist_ok=True)
(src / "bin/private.rs").write_text(main)
