"""Export the release to a fresh directory, optionally with local research instrumentation."""
import argparse
import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = "139e39d32f452fc86df4fcc0b93f2b9b2301da32"
SOURCES = "src Cargo.toml Cargo.lock rust-toolchain.toml examples tests benches README.md".split()


def export(dst, rev=BASE):
    dst.mkdir(parents=True, exist_ok=False)
    subprocess.run(["tar", "-x", "-C", dst], check=True, input=subprocess.check_output(
        ["git", "archive", rev, *SOURCES], cwd=ROOT))
    shutil.copyfile(HERE / "reader.rs", dst / "examples/reader.rs")


def insert(path, anchor, code, *, after=False, start=""):
    s = path.read_text()
    pos = s.index(anchor, s.index(start))
    pos += len(anchor) if after else 0
    path.write_text(s[:pos] + "\n" + code + "\n" + s[pos:])


def instrument(dst, dump):
    src = dst / "src"
    lib, op = src / "lib.rs", src / "open.rs"
    tour = src / "open/out_tail_tour.rs"
    flat = src / "open/endpoint/out_scratch_flat.rs"
    with lib.open("a") as f:
        f.write("""
std::thread_local! {
    pub(crate) static BIT: std::cell::Cell<u64> = const {std::cell::Cell::new(0)};
    pub(crate) static OBS: std::cell::RefCell<Vec<(&'static str,usize)>> =
        const {std::cell::RefCell::new(Vec::new())};
}
pub(crate) fn obs(name:&'static str, count:usize) {
    OBS.with_borrow_mut(|v| v.push((name,count)));
}
pub(crate) fn flush() {
    OBS.with_borrow_mut(|v| {
        let mut s = String::new();
        for (name,count) in v.drain(..) {
            use std::fmt::Write;
            writeln!(s,"event {} {} {}",BIT.get(),name,count).unwrap();
        }
        eprint!("{}",s);
    });
}
""")
    insert(src / "runs/ranks.rs", 'let records = unsafe { attempt(b, r, out, short) }?;', 'crate::obs("bitmaps", r.lit.len()*16);', after=True)
    insert(src / "parallel.rs", "let res = catch_unwind(AssertUnwindSafe(|| {", """
        crate::BIT.set(bit);
        crate::obs("syms", symbols.syms.bytes.len());
        let decode_begin = std::time::Instant::now();
""", start="fn worker<I:")
    insert(src / "parallel.rs", "crate::phase::whole_end();", """
        crate::obs("worker_ns", decode_begin.elapsed().as_nanos() as usize);
        crate::obs("result",res.as_ref().unwrap().as_ref().unwrap().len());
        crate::flush();
""", after=True, start="fn worker<I:")
    insert(src / "stream.rs", "let item = block::read_item_compact_with_scratch(", """
                    let scan_begin = std::time::Instant::now();""")
    insert(src / "stream.rs", "let used = br.bit_pos() - at % 8;", """
                    eprintln!("scan {} {} {}",at,index,scan_begin.elapsed().as_nanos());""", start="let scan_begin =")
    insert(lib,"let (crc, orig_ptr) = (b.crc, b.orig_ptr);","let front_begin = std::time::Instant::now();",start="pub(crate) fn decode_owned")
    insert(lib,"if queue_ranks(b, k, s) {", """
            obs("queued",1);
            obs("front_ns",front_begin.elapsed().as_nanos() as usize);""",after=True,start="pub(crate) fn decode_owned")
    insert(lib,'if let Some(n) = runs_n {',"""
        obs("records_ns",front_begin.elapsed().as_nanos() as usize);
        obs("records",s.runs.records().len());
        obs("n",n);
        let inv = std::time::Instant::now();""",after=True, start="pub(crate) fn decode_owned")
    insert(lib,'if let Some(computed) = settled_crc {',"""
        obs("inverse_ns",inv.elapsed().as_nanos() as usize);
        obs("fallback_settled",usize::from(settled_crc.is_some()));""",start="pub(crate) fn decode_owned")
    insert(lib,'let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);',
           'let rle_begin = std::time::Instant::now();',start='obs("inverse_ns"')
    insert(lib,'let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);',
           'obs("rle_ns",rle_begin.elapsed().as_nanos() as usize);',after=True,start='let rle_begin =')
    insert(lib,'let cooperative = s.inverse.wants_checkpoints();','obs("column",1);',start='obs("inverse_ns"')
    insert(op,'let ns = self.seat_strips(r)?;',"""
        let begin = std::time::Instant::now();""",start="fn run_ranks(")
    insert(op, 'kernel_hit!(RankBuilt);', """
        crate::obs("induct_ns",induct.elapsed().as_nanos() as usize);""",start="fn construct_ranks")
    insert(op,'self.elim_avx2 = avx2;', 'let induct = std::time::Instant::now();',start="fn construct_ranks")
    insert(op,'wire_fwd_edges::<CHUNK, STRIDE, _>(', 'let wire = std::time::Instant::now();',start='fn construct_ranks')
    insert(op,'Some((stats, r.mark, bits))', """
        crate::obs("wire_ns",wire.elapsed().as_nanos() as usize);""",start='fn construct_ranks')
    insert(op,'let mut out = take(n);', """
        crate::obs("build_ns",begin.elapsed().as_nanos() as usize);
        crate::obs("queued_bytes",used);
        crate::obs("n",n);
        crate::obs("m",stats.retained);
        crate::obs("strips",ns);
        crate::obs("runs",r.runs);
        crate::obs("steps",stats.steps);
        crate::obs("bands",stats.bands);
        crate::obs("codes",self.lens.len());
        crate::obs("dict_long",self.spelling.len());
        crate::obs("live_bytes",r.thin.0.iter().filter(|&&x|x!=0).count());
        crate::obs("edge_len",self.edges.len());

        crate::obs("epochs",r.m as usize >> 16);
        crate::obs("mark",mark as usize);
        crate::obs("bits",bits as usize);
""",start='fn run_ranks(')
    insert(lib, 'out.clear();', 'obs("n",n);', start='obs("column"')
    insert(op,'match self.tour.try_walk_settle(',"""
        crate::obs("m",stats.retained);
        crate::obs("mark",mark as usize);
        crate::obs("bits",bits as usize);
        crate::obs("bands",self.bands.len());
        crate::obs("codes",self.lens.len());
        crate::obs("dict_long",self.spelling.len());
""", start='let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(')
    bwt = src / "bwt.rs"
    walk = "walk_back_room_with_kernels(&mut self.tt, orig_ptr, out, &mut self.seg, k);"
    insert(bwt,'if !crate::runs::fill(r, n, &mut self.tt, k) {',"""
        let fill_begin = std::time::Instant::now();
        crate::obs("orig",orig_ptr as usize);
""")
    insert(bwt, walk, """
        crate::obs("fill_ns",fill_begin.elapsed().as_nanos() as usize);
        crate::obs("table",self.tt.0.len()*4);
        let walk_begin = std::time::Instant::now();
""")
    insert(bwt, walk,'crate::obs("seg_ns",walk_begin.elapsed().as_nanos() as usize);',after=True)
    insert(flat, 'let tape = e.tape;', 'crate::obs("node_bytes",4*live_nodes_words);',start='fn induced_out_scratch_flat_with')
    if dump:
        ranks = src / "runs/ranks.rs"
        insert(ranks,'let mut strip_records = 0usize;', 'let mut stores = Vec::new();',start='unsafe fn front(')
        insert(ranks,'let cur = at.as_mut_ptr().add(a);','stores.extend_from_slice(&[a as u8,w as u8]);',start='unsafe fn front(')
        insert(ranks,'f.strips.set_len(', """
        std::fs::write(format!("{}/{}.queue",std::env::var("DUMP").unwrap(),crate::BIT.get()),stores).unwrap();
""",start="unsafe fn front(")
        insert(bwt,walk,"""
        let mut bytes = Vec::new();
        for &e in &self.tt.0 { bytes.extend_from_slice(&e.to_le_bytes()); }
        std::fs::write(format!("{}/{}.tt",std::env::var("DUMP").unwrap(),crate::BIT.get()),bytes).unwrap();
""")
        image = """
        let mut bytes = Vec::new();
        for &e in &self.edges[..stats.retained] { bytes.extend_from_slice(&e.to_le_bytes()); }
        for b in &self.bands { bytes.extend_from_slice(&b.0.to_le_bytes()); }
        bytes.extend_from_slice(&self.lens);
        for slot in &self.inline16 { bytes.extend_from_slice(slot); }
        bytes.extend_from_slice(&self.spelling);

        std::fs::write(format!("{}/{}.bin",std::env::var("DUMP").unwrap(),crate::BIT.get()),bytes).unwrap();
"""
        insert(op,'let mut out = take(n);',image + """
        let mut f = std::io::BufWriter::new(std::fs::OpenOptions::new().append(true).open(format!("{}/{}.bin",std::env::var("DUMP").unwrap(),crate::BIT.get())).unwrap());
        for &v in &r.strips { std::io::Write::write_all(&mut f,&v.to_le_bytes()).unwrap(); }
""",start="fn run_ranks(")
        insert(op,'match self.tour.try_walk_settle(',image,start='let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(')
    insert(op,'let mut out = take(n);','crate::obs("out_len_in",out.len());',after=True,start="fn run_ranks(")
    insert(op,'self.seat_strips(r).expect("seated once");','crate::obs("retry",1);',start="fn run_ranks(")
    insert(flat,'let tape = e.tape;', 'crate::obs("tape",e.tape.stop);', start='fn induced_out_scratch_flat_with')
    insert(tour,'let Some((path, num_pages, seg_head, seg_tail, seg_tail_len))',"""
        let tick = std::time::Instant::now();""",start="fn try_walk_direct_settle")
    insert(tour,'let back_top = n - num_pages * U16_PAGE_BYTES;',"""
        crate::obs("chase_ns",tick.elapsed().as_nanos() as usize);
        crate::obs("pages",num_pages);
        let spell = std::time::Instant::now();""",start="fn try_walk_direct_settle")
    insert(tour, 'match self.spell_direct_settle(', 'let outcome = ', start="fn try_walk_direct_settle")
    insert(tour, 'None => SettleOutcome::RetryFromRuns,\n        }',""";
        crate::obs("spell_ns",spell.elapsed().as_nanos() as usize);
        outcome""",after=True, start="fn try_walk_direct_settle")
    insert(tour,'        bpos / 2','crate::obs("evac",bpos/2);',start="fn evacuate_to_edges_u16_with")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("dest", type=Path)
    p.add_argument("--instrument", choices=["times", "dump"])
    p.add_argument("--patch", type=Path)
    args = p.parse_args()
    export(args.dest)
    if args.patch:
        subprocess.run(["git","apply",args.patch.resolve()],cwd=args.dest,check=True)
    if args.instrument:
        instrument(args.dest,args.instrument == "dump")
