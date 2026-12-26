"""V91 and V92. Switch only the safe projection and its fresh recovery."""
from e7 import replace
from positions import ROOT,RANKS
import gaps,positions


def producer(previous,arm):
    assert arm in ("v91","v92")
    def edit(text,left,right,file=None):
        start=text.index(left)
        end=text.index(right,start)
        return text[:start]+((ROOT/(file+".rs")).read_text() if file else "")+text[end:]
    body=edit(previous,"    // The provisional next link","    // Every crossing")
    body=replace(body,"    let image = hdr[..WORDS * ns].as_chunks_mut::<WORDS>().0;",
                 """    if hdr.len() < 4 * ns { return None; }
    let (positions, queue) = hdr.split_at_mut(WORDS * ns);
    let image = positions.as_chunks_mut::<WORDS>().0;
    let tickets = queue[..2 * ns].as_chunks_mut::<2>().0;""")
    body=edit(body,"    // Three words per possible positive G","    macro_rules! append","early_b")
    body=edit(body,"    let mut at = guide + 3;\n    let [mut l","    macro_rules! common","early_splice")
    body=edit(body,"    x = 0;\n    let mut mass","    // PROJECTED_LISTS","early_end")
    body=replace(body,"    let tail = n.checked_sub(z)?;",(ROOT/(arm+".rs")).read_text()+
                 "    let tail = n.checked_sub(z)?;")
    assert "unsafe" not in body
    return body


def generate(text,arm,mode):
    # Use the tested F01 sparse view in both the new supplier and the cold
    # recovery. The fallback does not depend on any tentative image writes.
    f01=positions.builder(text,"f01","whole")
    ref=gaps.builder(f01,"x72",mode)
    ref=replace(ref,"// Recompute F03,","// Recompute F01,")
    start=ref.index("fn project_gaps(")
    end=ref.index("#[cold]",start)
    return ref[:start]+producer(ref[start:end],arm)+ref[end:]


def install(src,change,append,mode,arm):
    gaps.install(src,change,append,mode,"x72")
    f=src/RANKS
    text=f.read_text()
    offset=text.index("const WORDS: usize = 4;")
    f.write_text(text[:offset]+generate(text[:offset],arm,mode))
