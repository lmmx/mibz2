"""Install the charged route in a disposable export of the registered pin."""

import sys
from pathlib import Path

from export_utils import sub

HERE = Path(__file__).resolve().parent
DEST = Path(sys.argv[1]).resolve()
assert DEST.parent == HERE.parents[3] / "target"
assert not (DEST / ".git").exists() and (DEST / "probe-export").is_file()
SRC = DEST / "src"
OPEN = SRC / "open"
BASE = 256


def dictionary():
    """Compile the already frozen byte layers to immutable template data."""
    (C,) = [l for l in (HERE.parent / "tables.txt").read_text().splitlines() if l.startswith("C ")]
    table = [int(a) for a in C.split()[-1]]
    assert len(table) == 256
    rules = [(0, 0)] * 256
    words = []
    order = [[i for i, t in enumerate(table) if t == j] for j in range(5)]
    assert list(map(len, order)) == [218, 8, 8, 10, 12]
    for layer in order[1:]:
        width = len(words)
        if width:
            words.append(())
        for a in layer:
            rules[a] = len(words), width
            words.extend([(a, *w) if w else () for w in words[:width]])
            words.append((a,))
    assert len(words) == 11739
    assert len(set(words) - {()}) == 11582
    words = [(i,) for i in range(BASE)] + words
    n = len(words)
    with (OPEN / "lookup.rs").open("w") as f:
        print(f"pub(crate) const PREFIX:usize={n};", file=f)
        print(f"const RULE:[(u32,u32);256]={rules};", file=f)
        print("const ORDER:[&[usize];5]=[", file=f)
        for layer in order:
            print(f"&{layer},", file=f)
        print("];", file=f)
        print(f"pub(crate) static WIDTHS:[u8;PREFIX]={[len(w) for w in words]};", file=f)
        print("pub(crate) static SLOTS:[[u8;16];PREFIX]=[", file=f)
        for w in words:
            print(f"{list(w) + [0] * (16 - len(w))},", file=f)
        print("];", file=f)


def construction():
    """Only try_program may enter the new narrow forward constructor."""
    p = SRC / "open.rs"
    s = p.read_text()
    s = sub(
        s,
        "self.open.rle_meta.enabled = true;",
        """self.open.rle_meta.enabled = true;
        self.open.rle_meta.try_fence = true;""",
    )
    s = sub(
        s,
        "self.open.rle_meta.enabled = false;",
        """self.open.rle_meta.enabled = false;
        self.open.rle_meta.try_fence = false;""",
    )
    key = """        } else if QUEUE {
            wire_fwd_edges::<CHUNK, STRIDE>("""
    s = sub(
        s,
        key,
        """        } else if QUEUE && !wide && self.rle_meta.try_fence
            && self.rle_meta.enabled && self.rle_meta.valid
            && fence::fits(bits,m as usize,self.lens.len())
            && self.rle_meta.grouped.try_reserve_exact(self.bands.len()).is_ok() {
            fence::wire::<CHUNK, STRIDE>(out,&self.spill,heads,&self.bands,&cursors,
                bits,mark,&mut self.edges[..m as usize],&mut self.rle_meta);
"""
        + key,
    )
    s = sub(
        s,
        "        if captured.is_some() {",
        """        #[cfg(observe)]
        eprintln!("program {} {} {} {} {}", n,stats.retained,bits,self.open.rle_meta.visits,usize::from(captured.is_some()));
        if captured.is_some() {""",
    )
    p.write_text(s + "\nmod fence;\n")
    (OPEN / "fence.rs").write_bytes((HERE / "wire.rs").read_bytes())
    p = OPEN / "outq.rs"
    p.write_text(p.read_text() + '\n#[path = "fragments.rs"] mod fragments;\n')
    prior = HERE.parents[2] / "permutation-constructor-probes/radix-inline-wire"
    (OPEN / "fragments.rs").write_bytes((prior / "fragments.rs").read_bytes())


def intervals():
    """Classify changed targets relative to equal-letter intervals without rank inversion."""
    p = OPEN / "interval_rle.rs"
    s = p.read_text()
    s = sub(
        s,
        "    pub(crate) enabled: bool,",
        """    pub(crate) enabled: bool,
    pub(crate) try_fence: bool,
    pub(crate) visits: usize,
    pub(crate) grouped: Vec<AaBand>,""",
    )
    s = sub(
        s,
        "            enabled: false,",
        """            enabled: false,
            try_fence: false,
            visits: 0,
            grouped: Vec::new(),""",
    )
    s = sub(
        s,
        "        self.valid = false;",
        """        self.valid = false;
        self.visits = 0;
        self.grouped.clear();""",
    )
    # The stock path is byte-identity below 256. Fenced copies of the
    # same singletons live above 255. Both have unit length.
    s = sub(s, "if code < 256 {", "if lens[code as usize] == 1 {", 3)
    s = sub(s, "fn emit_band_range_hits(\n", "fn emit_band_range_hits(\n    fenced:bool,\n")
    s = sub(
        s,
        "    let y0 = slice[0] & mask;",
        """    // A changed target is strictly outside the whole queried
    // byte bucket. The second byte determines on which side it lies.
    let key=|e:u32|->u32 {
        let id=(e>>bits) as usize;
        if fenced && id<super::fence::PREFIX && lens[id]>1 {
            let b=inline16[id][1];
            debug_assert_ne!(a,b);
            if b<a {0} else {u32::MAX}
        } else { e&mask }
    };
    let y0=key(slice[0]);""",
    )
    s = sub(s, "let y1 = slice[slice.len() - 1] & mask;", "let y1=key(slice[slice.len()-1]);")
    s = sub(s, "if (slice[mid] & mask) < lo {", "if key(slice[mid])<lo {")
    s = sub(s, "let y = slice[i] & mask;", "let y=key(slice[i]);")
    s = sub(
        s,
        "                    emit_band_range_hits(\n",
        "                    emit_band_range_hits(\n                        o.rle_meta.visits!=0,\n",
        3,
    )
    s = sub(
        s,
        "            o.spelling.extend_from_slice(&o.rle_meta.edit_buf);",
        """            if o.rle_meta.visits!=0 && o.spelling.try_reserve(elen).is_err() {
                decline_reason=6;
                break 'edits;
            }
            o.spelling.extend_from_slice(&o.rle_meta.edit_buf);""",
    )
    p.write_text(s)


def program():
    """Retain the original guard checks before dispatching to the new chase."""
    p = OPEN / "out_tail_tour/program.rs"
    s = p.read_text()
    s = sub(s, "pub(crate) struct Program {", "pub(crate) struct Program {\n    prefixed:bool,")
    key = "        let (codes, spelled) = (o.lens.len(), o.spelling.len());"
    s = sub(
        s,
        key,
        """        if o.rle_meta.visits!=0 {
            return self.compressed(o,n,m,root,bits,stop,scratch);
        }
        self.prefixed=false;
"""
        + key,
    )
    p.write_text(s + "\nmod fenced;\n")
    (p.parent / "program/fenced.rs").write_bytes((HERE / "consume.rs").read_bytes())


dictionary()
construction()
intervals()
program()
