"""Inject the earlier whole X72 projection as a separate test-only oracle."""
from positions import ROOT,RANKS
from e7 import replace
import compact_guides,gaps,gaps_shadow


def install(src,change,append,arm,test=False):
    f=src/RANKS
    text=f.read_text()
    # Recover F03's unmodified cold routine, then apply the original X72
    # generator again. Check the paying body before adding test counters.
    old=text[text.index("fn recover_positions("):]
    old=replace(old,"fn recover_positions(","pub(super) fn position_nodes(")
    old=replace(old,"    // RECOVERY_COUNTERS","    // COUNTERS")
    ref=gaps.builder("#[inline(always)]\n"+old,"x72","whole")
    body=ref[ref.index("fn project_gaps("):ref.index("#[cold]")]
    assert compact_guides.producer(body,arm)==text[text.index("fn project_gaps("):text.index("#[cold]")]
    control=replace(body,"fn project_gaps(","fn independent_x72(")
    control=replace(control,"    // COUNTERS","    // No control logging.")
    assert "unsafe" not in control
    change(src,RANKS,"""    if let Some(triple) = project_gaps(ns,n,m,thin,thick,strips_raw,hdr,a,tape_limit,meta) {
        return triple;
    }""","""    let mut old = vec![0xddeeff00; a.len()];
    let mut header = vec![0xaacc33aa; hdr.len()];
    let mut context = meta.clone();
    let prior = independent_x72(
        ns,n,m,thin,thick,strips_raw,&mut header,&mut old,tape_limit,&mut context
    );
    let current = project_gaps(ns,n,m,thin,thick,strips_raw,hdr,a,tape_limit,meta);
    assert_eq!(prior, current, "width, live slots and removed mass");
    if let Some(triple) = current {
        let words=4*triple.0 as usize;
        assert_eq!(&a[..words], &old[..words], "every X72 cell before elimination");
        assert_eq!(&hdr[..4*ns], &header[..4*ns], "original ordered quad");
        assert_eq!(meta.positioned, context.positioned);
        assert_eq!(meta.ret_start, context.ret_start);
        assert_eq!(meta.hits, context.hits);
        return triple;
    }""")
    gaps_shadow.install(src,change,append,arm,test)
    if test:
        code=f.read_text().rstrip()
        assert code.endswith("}")
        code=code[:-1]+(ROOT/"guides_tests.rs").read_text()+"}\n"
        f.write_text(code)
    with f.open("a") as tail:
        tail.write("\n#[allow(clippy::too_many_arguments)]\n"+control)
