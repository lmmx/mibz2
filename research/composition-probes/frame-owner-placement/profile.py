"""Instrument the complete checked placement and clock a no-copy CRC ceiling."""
import stage, sys
from pathlib import Path

d=Path(sys.argv[1]).resolve()
src=d/"build/src"
path=src/"placed/contiguous.rs"
def edit(path, old, new):
    s=path.read_text()
    assert s.count(old)==1,old
    path.write_text(s.replace(old,new))

anchor="let len = rle::plan(&buf.pre, &mut buf.runs, k).ok()?;"
edit(path,anchor,"let begun=std::time::Instant::now(); "+anchor+"\n        buf.plan_ns=begun.elapsed().as_nanos();")
edit(path,"    pre: Vec<u8>,","    pre: Vec<u8>,\n    plan_ns: u128,")
path=src/"placed/contiguous/frame.rs"
anchor="        let p = dec.plan("
edit(path,anchor,"        let started=std::time::Instant::now();\n"+anchor)
anchor="        if buf.finish(out, k)? != p.crc {"
edit(path,anchor,"        let before=std::time::Instant::now();\n"+anchor)
anchor="        *plan = Some(p);"
edit(path,anchor,'''        let finished=std::time::Instant::now();
        // Grant a hot raw write already at the right address and no RLE1 edits,
        // but charge a CRC over the same number of raw bytes.
        std::hint::black_box(!crc::update_with(!0,std::hint::black_box(&buf.pre),k));
        let extra=finished.elapsed().as_nanos();
        eprintln!("{} {} {} {} {} {} {}",i,buf.pre.len(),p.len,before.duration_since(started).as_nanos(),buf.plan_ns,finished.duration_since(before).as_nanos(),extra);
''' + anchor)
