"""Generate two safe X72 producers. No changes to the paying consumer."""
from e7 import replace
from positions import ROOT,RANKS
import gaps


def producer(previous,arm):
    assert arm in ("h81","k84")
    a=previous.index("    // The provisional next link")
    b=previous.index("    // Every crossing",a)
    previous=previous[:a]+previous[b:]
    a=previous.index("    // Three words per possible positive G")
    b=previous.index("    // The positive A list",a)
    common=(ROOT/"compact_guides.rs").read_text()
    if arm=="h81":
        reserve="""let guide = 10 * (ns + 1);
    let (domain, pairs) = a[..4 * most].split_at_mut(guide);
    let offered = pairs.as_chunks_mut::<2>().0;"""
        offer="offered[count] = [from, (last << 16) | gap];"
        tail="""offered[count] = [n, (last << 16) | (n - x)];
        count += 1;"""
        prepare="""let mut at = guide / 2;
    let stop = at + count;"""
    else:
        reserve="""let domain = &mut *a;"""
        offer="offered[count] = last;"
        tail="// The trailing position is x. Do not write beyond s slots."
        prepare="""let mut trailing = x;
    let mut at = 0usize;"""
    common=replace(common,"// RESERVE",reserve)
    common=replace(common,"// OFFER",offer)
    common=replace(common,"// TAIL",tail)
    common=replace(common,"// PREPARE",prepare)
    body=previous[:a]+common+previous[b:]
    if arm=="k84":
        body=replace(body,"    let image = hdr[..WORDS * ns].as_chunks_mut::<WORDS>().0;",
                     """    if hdr.len() < 5 * ns { return None; }
    let (image, offered) = hdr.split_at_mut(WORDS * ns);
    let offered = &mut offered[..ns];
    let image = image.as_chunks_mut::<WORDS>().0;""")
    a=body.index("    let mut at = guide + 3;")
    b=body.index("    macro_rules! g_only",a)
    body=body[:a]+"""    let (mut l, mut r, mut after): (u32, u32, u32);
"""+(ROOT/(arm+".rs")).read_text()+"""    advance!();
"""+body[b:]
    body=replace(body,"            let succ = a[pred] >> 16;","""            // Previous G insertions can have changed the low half of
            // a[pred]. The next S is still the unmodified successor.
            let succ = if after as usize == ns { 0 } else { after + 1 };
            debug_assert_eq!(a[pred] >> 16, succ);
            debug_assert_eq!(a[4 * succ as usize] & 65535, after);""")
    body=replace(body,"a[4 * succ as usize] = (a[4 * succ as usize] & !65535) | last;",
                      "a[4 * succ as usize] ^= after ^ last;")
    assert "unsafe" not in body
    return body


def install(src,change,append,mode,arm):
    gaps.install(src,change,append,mode,"x72")
    f=src/RANKS
    text=f.read_text()
    start=text.index("fn project_gaps(")
    end=text.index("#[cold]",start)
    old=text[start:end]
    f.write_text(text[:start]+producer(old,arm)+text[end:])
