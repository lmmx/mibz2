"""The standard grouped-column and deferred-page complete reader arms."""

import hashlib
import importlib.util

from stage import HERE, T, groups, program, replace


def plain_group(f):
    s = f.read_text()
    body = (HERE / "groups.rs").read_text()
    body = replace(body, "one group and one source tile", "one group")
    body = replace(body, "table: &mut Table<'_>,", "counts: &mut [u32;256],")
    body = replace(body, "out: &mut [u16]", "out: &mut [std::mem::MaybeUninit<u8>]")
    body = (
        body[: body.index("        *dst = code;")]
        + """        counts[code as usize] += 1;
        dst.write(code);
        head=code;
"""
        + body[body.index("        i += 1;") :]
    )
    a = s.index(
        "                    // SAFETY: fill requires AVX2 and BMI2 and s is in 2..=255."
    )
    z = s.index("                    span = tail;", a) + len(
        "                    span = tail;"
    )
    s = (
        s[:a]
        + """                    let len=span.len().min(64-(q.next&63)).min(max-n);
                    // SAFETY: fill requires AVX2 and BMI2. The returned
                    // count is the prefix initialised by the loop.
                    let got=unsafe{group(&mut q,&mut data,counts,&span[..len],&mut out[n..n+len])};
                    debug_assert!(got>0);
                    n+=got;
                    span=&span[got..];"""
        + s[z:]
    )
    s = replace(s, "while let Some((&s, tail))", "while let Some((&s, _tail))")
    f.write_text(s + "\n" + body)


def late_source():
    spec = importlib.util.spec_from_file_location("tiles", T / "stage.py")
    tile = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(tile)
    # Both unmerged ingredients are on the ready tree. Keep the exact
    # generated source guard below, independent of the git fetch depth.
    tile.get = lambda name: (HERE / "support" / name).read_text()
    dates = (HERE / "support/split.rs").read_text()
    dated = program(dates)
    dated = dated[: dated.rindex("/// # Safety\n/// AVX2 and BMI2 must be available.")]
    text = (
        tile.kernel(True)
        + tile.local("construct.rs")
        + "\nmod carry {\n"
        + groups(dates)
        + "\n}\n"
        + "\nmod dated {\n"
        + dated
        + "\n}\npub(crate) unsafe fn column(b:&crate::block::CompactSymbols,ll:&mut Vec<u8>,cnt:&mut [u32;256])->Result<usize,crate::ErrorKind>{ unsafe {dated::fill(&b.seq_to_unseq,b.max_len,&b.syms.bytes,&b.syms.pos256,ll,cnt)} }\n"
    )
    assert (
        hashlib.sha256(text.encode()).hexdigest()
        == "db39e27ea276d582229930557a0c7a55482652029b24203141ada06c301504d5"
    )
    return text


def late(src, arm):
    (src / "bwt").mkdir(exist_ok=True)
    (src / "bwt/pages.rs").write_text(late_source())
    s = (src / "bwt.rs").read_text()
    s = replace(
        s,
        "pub trait InverseBwt: Default + Send {",
        """pub trait InverseBwt: Default + Send {
    #[doc(hidden)]
    fn late_segmented(&mut self)->Option<&mut crate::bwt::Segmented>{None}""",
    )
    s = replace(
        s, "pub struct Segmented {", "pub struct Segmented {\n    late: pages::Pages,"
    )
    v = "impl InverseBwt for Segmented {"
    end = s.index("\n}", s.index(v))
    s = (
        replace(
            s[:end],
            'let mut v = vec![Buffer::of("tt", &self.tt.0)];',
            """let mut v = vec![Buffer::of("tt", &self.tt.0)];
        if self.late.words.capacity()>0{
            v.push(Buffer::of("late.words",&self.late.words));
            v.push(Buffer::of("late.base",&self.late.base));
        }""",
        )
        + s[end:]
    )
    methods = (HERE / "readers.rs").read_text()
    if arm == "dated16":
        methods = replace(
            methods,
            "let n = self.late.direct(b)?;",
            """// SAFETY: eligible requires AVX2 and BMI2.
        let n=unsafe{pages::column(b,_ll,_counts)}?;
        assert!(self.late.construct(n,_counts,pages::Input::Column(_ll)));""",
        )
    (src / "bwt.rs").write_text(s + "\nmod pages;\n" + methods)
    for file, head, body in [
        ("bwt.rs", "impl InverseBwt for Segmented {", "Some(self)"),
        (
            "cells.rs",
            "impl<const F: bool> InverseBwt for CellsKernel<F> {",
            "if F {None} else {Some(&mut self.state.fallback)}",
        ),
        (
            "cells_lazy.rs",
            "impl<const V: u8, const F: bool> InverseBwt for CellsVariant<V, F> {",
            "self.0.late_segmented()",
        ),
        (
            "open.rs",
            "impl<const FORCED: bool> InverseBwt for OpenCellsOf<FORCED> {",
            "if FORCED {None} else {Some(&mut self.fallback)}",
        ),
        (
            "open.rs",
            "impl InverseBwt for SeqRouted {",
            "self.sym_open=false; self.cells.late_segmented()",
        ),
    ]:
        f = src / file
        f.write_text(
            replace(
                f.read_text(),
                head,
                head
                + "\n    fn late_segmented(&mut self)->Option<&mut crate::bwt::Segmented>{"
                + body
                + "}\n",
            )
        )
    f = src / "lib.rs"
    s = f.read_text()
    for name, finish, mark in [
        (
            "decode_block_compact",
            "return finish(&s.ll,b.crc,k,out);",
            "    let n = if cooperative {",
        ),
        (
            "decode_owned",
            "finish(&s.ll,b.crc,k,&mut out)?; return Ok(out);",
            "    let cooperative = s.inverse.wants_checkpoints();\n    let n = {",
        ),
    ]:
        start = s.index("pub(crate) fn " + name + "<")
        offset = s.index(mark, start)
        assert s.index("\n}", start) > offset
        take = (
            "let mut out=take(n,std::mem::take(&mut b.syms)); out.clear();"
            if name == "decode_owned"
            else ""
        )
        code = """
    #[cfg(not(any(feature="scan-oracle",feature="ideal-mtf")))]
    if bwt::eligible(b,k) {
        if let Some(seg)=s.inverse.late_segmented(){
            let n=seg.prepare_late(b,&mut s.ll,&mut s.counts)?;
            TAKE
            #[cfg(feature="trace")]
            trace::mark_sized(trace::Kind::InvertStart,trace::NONE,n as u64,trace::UNREAD);
            seg.finish_late(b.orig_ptr,&mut s.ll);
            #[cfg(feature="trace")]
            trace::mark(trace::Kind::InvertEnd,trace::NONE);
            #[cfg(any(test,feature="trace"))]
            s.record_allocation(trace::OutputRoute::ColumnInPlace,n,b.max_len,k);
            let _=n;
            FINISH
        }
    }
""".replace("TAKE", take).replace("FINISH", finish)
        s = s[:offset] + code + s[offset:]
    f.write_text(s)


def install(dest, arm):
    src = dest / "src"
    if arm in ("group", "group-lf"):
        plain_group(src / "mtf/dates.rs")
    elif arm in ("dated16", "fused"):
        late(src, arm)
    else:
        raise ValueError(arm)
