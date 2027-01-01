// This module is appended to stream_composed.rs only in a disposable build.
// Synchronize after the last block, before dropping any retained scratch.
pub fn span_probe() {
    use std::sync::{Barrier, atomic::AtomicUsize};
    use std::time::Instant;
    use stats_alloc::{StatsAlloc, INSTRUMENTED_SYSTEM};
    #[global_allocator]
    static ALLOC: &StatsAlloc<std::alloc::System> = &INSTRUMENTED_SYSTEM;
    fn live() -> usize {
        let s = ALLOC.stats();
        s.bytes_allocated - s.bytes_deallocated
    }
    let args: Vec<_> = std::env::args().collect();
    let width: usize = args[1].parse().unwrap();
    let input = std::fs::read(&args[2]).unwrap();
    let mut positions = vec![];
    find_blocks(&input, 0, last_probe(input.len()), &mut positions);
    let mut level = 9;
    let mut jobs = vec![];
    for (i,&bit) in positions.iter().enumerate() {
        level = header_level(&input, bit).unwrap_or(level);
        let end = positions.get(i+1).copied().unwrap_or(input.len() as u64 * 8);
        jobs.push((bit, end, level));
    }
    let repeats: usize = args[3].parse().unwrap();
    let n = jobs.len()*repeats;
    let shared = Shared::new(Box::new(std::io::empty()), width-1, Kernels::detect());
    let next = AtomicUsize::new(0);
    let fence = Barrier::new(width+1);
    let (tx,rx) = std::sync::mpsc::sync_channel(0);
    let origin = Instant::now();
    std::thread::scope(|scope| {
        for owner in 0..width {
            let (input,jobs,shared,next,fence,tx) = (&input,&jobs,&shared,&next,&fence,tx.clone());
            scope.spawn(move || {
                let mut dec = WorkerDec::default();
                fence.wait();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= n {break;}
                    let (bit,end,level) = jobs[i%jobs.len()];
                    let start = origin.elapsed().as_nanos();
                    let done = decode_candidate(input,bit,end,level,shared.kernels,&mut dec,
                                                &shared.shelf,shared).unwrap();
                    let stop = origin.elapsed().as_nanos();
                    let links = LINKS.with(|c|c.replace(0)); tx.send((owner,i,start,stop,end-bit,links,done.bytes)).unwrap();
                }
                fence.wait();
                fence.wait();
                drop(dec);
                fence.wait();
                fence.wait();
            });
        }
        let mut buf = vec![0u8; 65536];
        let mut rows = Vec::with_capacity(n);
        let start = origin.elapsed().as_nanos();
        fence.wait();
        for _ in 0..n {
            let (owner,i,a,b,bits,links,v) = rx.recv().unwrap();
            for block in v.chunks(buf.len()) {
                buf[..block.len()].copy_from_slice(block);
                std::hint::black_box(&buf[..block.len()]);
            }
            rows.push((owner,i,a,b,bits,links,v.len()));
            shared.recycle_out(v);
        }
        let stop = origin.elapsed().as_nanos();
        fence.wait();
        let before = live();
        fence.wait();
        fence.wait();
        let scratch = before - live();
        fence.wait();
        let out = shared.lock().free_out_bytes;
        let syms = shared.shelf.syms.lock().unwrap().iter().map(|v|v.bytes.capacity()).sum::<usize>();
        let queues = shared.shelf.queues.lock().unwrap().iter().map(Vec::capacity).sum::<usize>();
        println!("{} {} {} {} {} {}",start,stop,scratch,out,syms,queues);
        for (owner,i,a,b,bits,links,len) in rows {
            println!("{owner} {i} {a} {b} {bits} {links} {len}");
        }
    });
}

thread_local! {
    static LINKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
pub(crate) fn count_links(n: usize) {
    LINKS.with(|c| c.set(c.get() + n));
}
