//! `BzReader`: a .bz2 from any `Read`, as a `Read` of its decoded bytes, on the calling
//! thread or block-parallel; and `scan`, the blocks of a .bz2 in memory without decoding
//! them past their Huffman symbols (for a caller that splits the work itself).

use crate::block::SymBuf;
use crate::parallel::{Plan, SLOTS_PER_THREAD};
use crate::stream::{CompactEvent, Scanner, SliceSource, Source};
use crate::{
    decode_routed_block_compact, decode_routed_block_compact_or_defer, Error, ErrorKind, Kernels,
    Scratch, SeqBlock, StreamDecoder,
};
use std::io::{self, BufRead, Read};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// The input chunks a parallel `BzReader` reads from its source
const CHUNK: usize = 4 << 20;
/// Bytes a sequential reader's window keeps behind it before it drops them
const COMPACT: usize = 4 << 20;

/// A .bz2 stream (or several, one after another) read from `R`, decoded.
///
/// - `BzReader::new(r)` decodes on the calling thread, a block at a time, routing each
///   block per `R_rec_sym` to OpenCells or Cells (with Segmented fallback).
/// - `BzReader::parallel(r, threads)` decodes `threads` blocks at once on worker threads
///   (plus one reading the stream in order and one reading `r`), in order.
///
/// Every block's CRC and every stream's combined CRC are checked; a bad stream is an
/// `io::Error` of kind `InvalidData` wrapping this crate's `Error`, after every byte of
/// the blocks before the bad one has been read.
///
/// It is a `BufRead` too: `fill_buf` lends the decoded block itself (the rest of it), so
/// a caller that takes the bytes from there saves `read`'s copy of each into its buffer.
///
/// A parallel reader reads `r` on a thread of its own. If `r`'s `read` panics, that thread
/// cancels the decode as it unwinds, and the next read fails with an `io::Error` saying the
/// input's reader panicked (the bytes of the blocks before may or may not have been read).
/// Nothing is promised past that: an abort (an out-of-memory one among them) ends the
/// process, and a `read` that blocks for ever is never interrupted (dropping the reader
/// leaves that thread to finish it).
pub struct BzReader<R> {
    inner: Inner<R>,
}

enum Inner<R> {
    Seq(Box<Seq<R>>),
    Par(Par),
    Pool(Box<PoolRead>),
    Composed(Box<crate::stream_composed::ComposedStream>),
}

/// An in-memory input the pool reads (`parallel_in_memory`), shared with production's reader
/// should the pool's chain hand the input over
#[derive(Clone)]
struct Shared(Arc<dyn AsRef<[u8]> + Send + Sync>);

impl AsRef<[u8]> for Shared {
    fn as_ref(&self) -> &[u8] {
        (*self.0).as_ref()
    }
}

/// `parallel_in_memory`'s reader at the measured cell: the whole-block pool's blocks, lent
struct PoolRead {
    lent: crate::pooled::Lent<Shared>,
    threads: usize,
    /// how much of the block lent is read
    at: usize,
    /// production's reader for the rest, once the pool's chain does not accept the input
    rest: Option<Box<BzReader<io::Cursor<Shared>>>>,
}

impl PoolRead {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.rest.is_none() && self.at >= self.lent.cur().len() {
            self.at = 0;
            if let Err(delivered) = self.lent.next() {
                self.rest = Some(Box::new(self.hand_over(delivered)?));
            }
        }
        match &mut self.rest {
            Some(r) => r.fill_buf(),
            None => Ok(&self.lent.cur()[self.at..]),
        }
    }

    /// Production's reader (`BzReader::parallel`) on the whole input, past the `delivered`
    /// bytes the pool handed out: the pool's blocks were production's, so the rest, and any
    /// error, are exactly what production would give next
    fn hand_over(&self, delivered: u64) -> io::Result<BzReader<io::Cursor<Shared>>> {
        let mut r = BzReader::parallel(io::Cursor::new(self.lent.data().clone()), self.threads);
        let mut skip = delivered;
        while skip > 0 {
            let n = r
                .fill_buf()?
                .len()
                .min(skip.try_into().unwrap_or(usize::MAX));
            if n == 0 {
                // (production ended before the bytes the pool delivered: never, as the pool
                // delivers only blocks production decodes the same)
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "the stream decoder ended before the whole-block pool's output",
                ));
            }
            r.consume(n);
            skip -= n as u64;
        }
        Ok(r)
    }

    fn consume(&mut self, amt: usize) {
        match &mut self.rest {
            Some(r) => r.consume(amt),
            None => self.at = (self.at + amt).min(self.lent.cur().len()),
        }
    }
}

/// Chunk size for lending deferred high-expansion blocks through `BufRead::fill_buf`.
const DEFERRED_CHUNK: usize = 256 << 10;

struct Seq<R> {
    scanner: Scanner<ReadSource<R>>,
    kernels: Kernels,
    scratch: Scratch<crate::open::SeqRouted>,
    syms: SymBuf,
    out: Vec<u8>,
    at: usize,
    deferred: Option<(crate::rle::DeferredRle, bool)>,
    done: bool,
    failed: Option<Error>,
}

struct Par {
    dec: Arc<StreamDecoder>,
    feeder: Option<JoinHandle<()>>,
    read_error: Arc<Mutex<Option<io::Error>>>,
    /// the block `fill_buf` lends (`StreamDecoder::read_block`), and how much of it is read
    cur: Vec<u8>,
    at: usize,
    deferred: Option<crate::rle::DeferredRle>,
}

impl<R: Read> BzReader<R> {
    /// Decode on the calling thread, with the fastest kernels this CPU has
    pub fn new(r: R) -> Self {
        Self::with_kernels(r, Kernels::detect())
    }

    /// Decode on the calling thread, with the kernels given (`Kernels::scalar()`: the
    /// portable ones)
    pub fn with_kernels(r: R, kernels: Kernels) -> Self {
        let src = ReadSource {
            r,
            buf: Vec::new(),
            base: 0,
            released: 0,
            eof: false,
        };
        BzReader {
            inner: Inner::Seq(Box::new(Seq {
                scanner: Scanner::new(src),
                kernels,
                scratch: Scratch::default(),
                syms: SymBuf::default(),
                out: Vec::new(),
                at: 0,
                deferred: None,
                done: false,
                failed: None,
            })),
        }
    }
}

impl<R> BzReader<R> {
    /// Testing: the parallel decoder this reader runs (None for a sequential reader), so a
    /// test can see which decoder `parallel`/`parallel_with` built (`is_service`,
    /// `is_pipelined`, `threads`, `window`)
    #[doc(hidden)]
    pub fn parallel_decoder(&self) -> Option<&StreamDecoder> {
        match &self.inner {
            Inner::Par(p) => Some(&p.dec),
            Inner::Seq(_) | Inner::Pool(_) | Inner::Composed(_) => None,
        }
    }
}

impl<T: AsRef<[u8]> + Send + Sync + 'static> BzReader<io::Cursor<T>> {
    /// A .bz2 held whole in memory (a `Vec<u8>`, an `Arc<[u8]>`, a `&'static [u8]`, a memory
    /// map), decoded on `threads` threads: the same bytes, and the same errors at the same
    /// place, as `BzReader::parallel(io::Cursor::new(data), threads)`.
    ///
    /// With the whole input at hand it need not be read in order: where the general
    /// dispatch admits the whole-block pool (`parallel::pool_workers`: with the default
    /// `par-fused` feature, pinned one CPU a core from `parallel::PAR_FUSED_PINNED_FROM_CORES`
    /// cores and threads with `threads - 1` background workers beside the caller, or a shared
    /// affinity of at least `parallel::DIRECT_FROM_CORES` physical cores with either
    /// `threads >= DIRECT_FROM_CORES` using `min(threads, cores) - 1` background workers or
    /// `2 <= threads <= parallel::PAR_FUSED_SPARE_TO_THREADS` using `threads` background workers
    /// for spare-core parity with the stream decoder's scanner thread), this decodes with the
    /// whole-block pool instead. Its blocks are lent through `fill_buf`, as `parallel`'s are.
    /// Anything the pool's chain does not accept as it stands (a malformed or truncated
    /// stream, trailing bytes) is handed to `parallel`'s decoder from the byte it reached, so
    /// every byte and error is production's. Everywhere else (`all_1t`, `all_4t` to `all_7t`,
    /// `<8` shared cores, CPU quota, missing kernels, forced plan) it is `parallel`.
    pub fn parallel_in_memory(data: T, threads: usize) -> Self {
        let workers = crate::parallel::pool_workers_here(threads, Kernels::detect());
        Self::parallel_in_memory_as(data, threads, workers)
    }

    /// Testing and the harness: `parallel_in_memory` with its dispatch given, the whole-block
    /// pool on `Some(workers)` workers wherever this runs, or `parallel` on `None`
    #[doc(hidden)]
    pub fn parallel_in_memory_as(data: T, threads: usize, workers: Option<usize>) -> Self {
        match workers {
            Some(workers) => BzReader {
                inner: Inner::Pool(Box::new(PoolRead {
                    lent: crate::pooled::Lent::new(Shared(Arc::new(data)), workers),
                    threads,
                    at: 0,
                    rest: None,
                })),
            },
            None => BzReader::parallel(io::Cursor::new(data), threads),
        }
    }
}

impl<R: Read + Send + 'static> BzReader<R> {
    /// Decode on `threads` threads (at least 1), with at most `SLOTS_PER_THREAD` x `threads`
    /// blocks in flight (`parallel::SLOTS_PER_THREAD`), spent as `StreamDecoder::new` plans them (a block a worker, or teams
    /// sharing each block on 6 or more physical cores: `Plan::for_threads`; pipelined
    /// teams at three teams of three, `parallel::PIPELINED_PLAN`)
    pub fn parallel(r: R, threads: usize) -> Self {
        let k = Kernels::detect();
        if let Some(workers) = crate::parallel::composed_workers_here(threads, k) {
            return BzReader {
                inner: Inner::Composed(Box::new(crate::stream_composed::ComposedStream::new(
                    r, workers, k,
                ))),
            };
        }
        Self::parallel_with(r, threads, SLOTS_PER_THREAD * threads.max(1), k)
    }

    /// `parallel`, with the blocks in flight (`slots`, at least `threads`; scaled to the
    /// teams where it plans teams) and the kernels given
    pub fn parallel_with(r: R, threads: usize, slots: usize, kernels: Kernels) -> Self {
        Self::on(r, StreamDecoder::new(threads, slots, kernels))
    }

    /// Decode as `plan` says (production's workers, or cooperative teams: `Plan`), with
    /// `slots` blocks in flight and the kernels given
    pub fn parallel_planned(r: R, plan: Plan, slots: usize, kernels: Kernels) -> Self {
        Self::on(r, StreamDecoder::planned(plan, slots, kernels))
    }

    /// `threads` workers of a block each, with lazy letters or without, whatever the thread
    /// count (`StreamDecoder::workers`): for the bench arms that compare the two. `slots`
    /// blocks in flight and the kernels given.
    #[doc(hidden)]
    pub fn parallel_workers(
        r: R,
        threads: usize,
        slots: usize,
        kernels: Kernels,
        lazy: bool,
    ) -> Self {
        Self::on(r, StreamDecoder::workers(threads, slots, kernels, lazy))
    }

    /// `parallel`, with the lazy kernel replaced by `I` wherever production would invert
    /// with lazy letters, and nothing else changed (`StreamDecoder::new_lazy_as`): for the
    /// bench arms that compare another kernel with production's own decoder
    #[doc(hidden)]
    pub fn parallel_lazy_as<I: crate::bwt::InverseBwt + 'static>(r: R, threads: usize) -> Self {
        Self::on(
            r,
            StreamDecoder::new_lazy_as::<I>(
                threads,
                SLOTS_PER_THREAD * threads.max(1),
                Kernels::detect(),
            ),
        )
    }

    /// `threads` workers of a block each, inverting with `I` whatever the thread count
    /// (`StreamDecoder::workers_with`): for the bench arms that compare another kernel with
    /// the shipped one. `slots` blocks in flight and the kernels given.
    #[doc(hidden)]
    pub fn parallel_workers_with<I: crate::bwt::InverseBwt + 'static>(
        r: R,
        threads: usize,
        slots: usize,
        kernels: Kernels,
    ) -> Self {
        Self::on(r, StreamDecoder::workers_with::<I>(threads, slots, kernels))
    }

    /// Research, opt-in (`memory-lever`): workers with the experiment's staged Cells kernel,
    /// or with lazy letters (`StreamDecoder::lever`), with `slots` blocks in flight and the
    /// kernels given
    #[cfg(feature = "memory-lever")]
    #[doc(hidden)]
    pub fn parallel_lever(
        r: R,
        threads: usize,
        slots: usize,
        kernels: Kernels,
        lazy: bool,
    ) -> Self {
        Self::on(r, StreamDecoder::lever(threads, slots, kernels, lazy))
    }

    /// Research, opt-in: `teams` pipelined teams of `k` (`StreamDecoder::pipelined`),
    /// with `slots` blocks in flight and the kernels given
    #[doc(hidden)]
    pub fn parallel_pipelined(
        r: R,
        teams: usize,
        k: usize,
        slots: usize,
        kernels: Kernels,
    ) -> Self {
        Self::on(r, StreamDecoder::pipelined(teams, k, slots, kernels))
    }

    /// Research, opt-in: `parallel_pipelined` with its levers
    /// (`StreamDecoder::pipelined_levers`)
    #[doc(hidden)]
    pub fn parallel_pipelined_levers(
        r: R,
        teams: usize,
        k: usize,
        slots: usize,
        kernels: Kernels,
        levers: crate::parallel::Levers,
    ) -> Self {
        Self::on(
            r,
            StreamDecoder::pipelined_levers(teams, k, slots, kernels, levers),
        )
    }

    /// Research, opt-in: the service core (`StreamDecoder::service`): `teams` teams of `k`
    /// that only build and walk, and `services` service workers doing every block's serial
    /// stages, with `slots` blocks in flight and the kernels given
    #[doc(hidden)]
    pub fn parallel_service(
        r: R,
        teams: usize,
        k: usize,
        services: usize,
        slots: usize,
        kernels: Kernels,
    ) -> Self {
        Self::on(
            r,
            StreamDecoder::service(teams, k, services, slots, kernels),
        )
    }

    fn on(mut r: R, dec: StreamDecoder) -> Self {
        let dec = Arc::new(dec);
        let read_error = Arc::new(Mutex::new(None));
        let (d, e) = (dec.clone(), read_error.clone());
        let feeder = std::thread::Builder::new()
            .name("mibz2-read".into())
            .spawn(move || {
                // (a panic in `r`'s read unwinds this thread: the guard then records it as
                // the read's error and cancels the decode, so the reader is not left
                // waiting for input that will never come)
                let _unwind = CancelOnUnwind(&d, &e);
                loop {
                    // (a chunk the scanner is done with, where there is one: its bytes are
                    // overwritten, so it is not zeroed again unless it grows; else a new one,
                    // zeroed by the allocator, so that a short input touches only its pages)
                    let mut buf = d.spare();
                    if buf.capacity() < CHUNK {
                        buf = vec![0u8; CHUNK];
                    }
                    buf.resize(CHUNK, 0);
                    let n = match read_full(&mut r, &mut buf) {
                        Ok(n) => n,
                        Err(err) => {
                            *e.lock().unwrap_or_else(|p| p.into_inner()) = Some(err);
                            d.cancel();
                            return;
                        }
                    };
                    if n == 0 {
                        break;
                    }
                    buf.truncate(n);
                    if d.write(buf).is_err() {
                        return;
                    }
                }
                d.close();
            })
            .expect("spawn the bz2 reader thread");
        BzReader {
            inner: Inner::Par(Par {
                dec,
                feeder: Some(feeder),
                read_error,
                cur: Vec::new(),
                at: 0,
                deferred: None,
            }),
        }
    }
}

/// A parallel reader's feeder's guard: if the feeder unwinds (its source's `read`
/// panicked), the decode is cancelled and the reader's next read fails with an
/// `io::Error` saying so, instead of waiting for input that will never come
struct CancelOnUnwind<'a>(&'a StreamDecoder, &'a Mutex<Option<io::Error>>);

impl Drop for CancelOnUnwind<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            *self.1.lock().unwrap_or_else(|p| p.into_inner()) =
                Some(io::Error::other("the input's reader panicked"));
            self.0.cancel();
        }
    }
}

/// Fill `buf` as far as `r` goes (fewer bytes only at its end)
fn read_full<R: Read>(r: &mut R, buf: &mut [u8]) -> io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

impl<R: Read> Read for BzReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match &mut self.inner {
            Inner::Seq(s) => s.read(buf),
            Inner::Par(p) => {
                // (the rest of a block `fill_buf` lent first)
                if p.at < p.cur.len() {
                    let n = buf.len().min(p.cur.len() - p.at);
                    buf[..n].copy_from_slice(&p.cur[p.at..p.at + n]);
                    p.at += n;
                    return Ok(n);
                }
                if let Some(d) = &mut p.deferred {
                    if buf.is_empty() {
                        return Ok(0);
                    }
                    let n = d.expand_into_slice(buf);
                    if d.remaining() == 0 {
                        if let Some(done) = p.deferred.take() {
                            p.dec.recycle(done.into_parts().0);
                        }
                    }
                    return Ok(n);
                }
                p.dec.read(buf).map_err(|e| p.error(e))
            }
            Inner::Pool(p) => {
                let b = p.fill_buf()?;
                let n = buf.len().min(b.len());
                buf[..n].copy_from_slice(&b[..n]);
                p.consume(n);
                Ok(n)
            }
            Inner::Composed(c) => c.read(buf),
        }
    }

    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> io::Result<usize> {
        match &mut self.inner {
            Inner::Seq(s) => s.read_to_end(buf),
            Inner::Par(p) => p.read_to_end(buf),
            Inner::Pool(p) => {
                let start = buf.len();
                loop {
                    let b = p.fill_buf()?;
                    if b.is_empty() {
                        return Ok(buf.len() - start);
                    }
                    let n = b.len();
                    buf.extend_from_slice(b);
                    p.consume(n);
                }
            }
            Inner::Composed(c) => c.read_to_end(buf),
        }
    }

    fn read_to_string(&mut self, buf: &mut String) -> io::Result<usize> {
        let mut raw = std::mem::take(buf).into_bytes();
        let orig_len = raw.len();
        match self.read_to_end(&mut raw) {
            Ok(n) => match String::from_utf8(raw) {
                Ok(s) => {
                    *buf = s;
                    Ok(n)
                }
                Err(err) => {
                    let utf8_err = err.utf8_error();
                    let mut bytes = err.into_bytes();
                    bytes.truncate(orig_len);
                    *buf = String::from_utf8(bytes).expect("original String bytes are valid UTF-8");
                    Err(io::Error::new(io::ErrorKind::InvalidData, utf8_err))
                }
            },
            Err(e) => {
                raw.truncate(orig_len);
                *buf = String::from_utf8(raw).expect("original String bytes are valid UTF-8");
                Err(e)
            }
        }
    }
}

impl<R: Read> BufRead for BzReader<R> {
    #[inline]
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        match &mut self.inner {
            Inner::Seq(s) => {
                if s.at >= s.out.len() {
                    s.fill()?;
                }
                Ok(&s.out[s.at..])
            }
            Inner::Par(p) => {
                while p.at >= p.cur.len() {
                    p.at = 0;
                    if let Some(d) = &mut p.deferred {
                        let chunk = d.remaining().min(DEFERRED_CHUNK);
                        p.cur.resize(chunk, 0);
                        let n = d.expand_into_slice(&mut p.cur[..chunk]);
                        p.cur.truncate(n);
                        if d.remaining() == 0 {
                            if let Some(done) = p.deferred.take() {
                                p.dec.recycle(done.into_parts().0);
                            }
                        }
                        if n > 0 {
                            break;
                        }
                        continue;
                    }
                    let spent = std::mem::take(&mut p.cur);
                    match p.dec.read_block_output(spent) {
                        Ok(Some(crate::BlockOutput::Expanded(v))) => {
                            p.cur = v;
                            break;
                        }
                        Ok(Some(crate::BlockOutput::Deferred(d))) => {
                            p.deferred = Some(d);
                        }
                        Ok(None) => break,
                        Err(e) => return Err(p.error(e)),
                    }
                }
                Ok(&p.cur[p.at..])
            }
            Inner::Pool(p) => p.fill_buf(),
            Inner::Composed(c) => c.fill_buf(),
        }
    }

    #[inline]
    fn consume(&mut self, amt: usize) {
        match &mut self.inner {
            Inner::Seq(s) => s.at = (s.at + amt).min(s.out.len()),
            Inner::Par(p) => p.at = (p.at + amt).min(p.cur.len()),
            Inner::Pool(p) => p.consume(amt),
            Inner::Composed(c) => c.consume(amt),
        }
    }
}

impl Par {
    /// Drain whole decoded blocks directly into `buf` without `default_read_to_end`'s
    /// spare-capacity zero-initialization or intermediate chunking.
    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> io::Result<usize> {
        let start = buf.len();
        if self.at < self.cur.len() {
            if buf.is_empty() && buf.capacity() == 0 && self.at == 0 {
                *buf = std::mem::take(&mut self.cur);
            } else {
                buf.extend_from_slice(&self.cur[self.at..]);
            }
        }
        self.at = 0;
        if let Some(mut d) = self.deferred.take() {
            d.expand_rest_into(buf);
            self.dec.recycle(d.into_parts().0);
        }
        let mut spent = std::mem::take(&mut self.cur);
        loop {
            match self.dec.read_block_output(spent) {
                Ok(Some(crate::BlockOutput::Expanded(v))) => {
                    if buf.is_empty() && buf.capacity() == 0 {
                        *buf = v;
                        spent = Vec::new();
                    } else {
                        buf.extend_from_slice(&v);
                        spent = v;
                    }
                }
                Ok(Some(crate::BlockOutput::Deferred(mut d))) => {
                    d.expand_rest_into(buf);
                    spent = d.into_parts().0;
                }
                Ok(None) => return Ok(buf.len() - start),
                Err(e) => return Err(self.error(e)),
            }
        }
    }

    /// The decoder's error as the reader's: the input's own error, if reading it failed
    fn error(&self, e: Error) -> io::Error {
        if let Some(err) = self
            .read_error
            .lock()
            .unwrap_or_else(|x| x.into_inner())
            .take()
        {
            return err;
        }
        e.into()
    }
}

impl<R: Read> Seq<R> {
    fn reclaim_deferred(&mut self, d: crate::rle::DeferredRle, from_rle: bool) {
        let (buf, runs) = d.into_parts();
        if from_rle {
            self.scratch.rle = buf;
        } else {
            self.scratch.ll = buf;
        }
        self.scratch.rle_runs = runs;
    }

    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if let Some(e) = &self.failed {
            return Err(e.clone().into());
        }
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            if self.at < self.out.len() {
                let n = buf.len().min(self.out.len() - self.at);
                buf[..n].copy_from_slice(&self.out[self.at..self.at + n]);
                self.at += n;
                return Ok(n);
            }
            if let Some((d, from_rle)) = &mut self.deferred {
                let n = d.expand_into_slice(buf);
                if d.remaining() == 0 {
                    let from_rle = *from_rle;
                    if let Some((done, _)) = self.deferred.take() {
                        self.reclaim_deferred(done, from_rle);
                    }
                }
                if n > 0 {
                    return Ok(n);
                }
                continue;
            }
            if self.done {
                return Ok(0);
            }
            self.fill_next_block()?;
        }
    }

    /// Decode every remaining block directly into `buf`, eliminating both
    /// `default_read_to_end`'s spare-capacity zeroing and the intermediate `self.out` copy.
    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> io::Result<usize> {
        if let Some(e) = &self.failed {
            return Err(e.clone().into());
        }
        let start = buf.len();
        if self.at < self.out.len() {
            buf.extend_from_slice(&self.out[self.at..]);
            self.out.clear();
            self.at = 0;
        }
        if let Some((mut d, from_rle)) = self.deferred.take() {
            d.expand_rest_into(buf);
            self.reclaim_deferred(d, from_rle);
        }
        while !self.done {
            match self.scanner.next_compact(std::mem::take(&mut self.syms)) {
                Ok(CompactEvent::Block {
                    index,
                    bit,
                    symbols,
                    ..
                }) => {
                    let before = buf.len();
                    let res =
                        decode_routed_block_compact(&symbols, self.kernels, &mut self.scratch, buf);
                    self.syms = symbols.syms;
                    if let Err(kind) = res {
                        buf.truncate(before);
                        let err = Error {
                            kind,
                            block: Some(index),
                            bit: Some(bit),
                        };
                        self.failed = Some(err.clone());
                        return Err(err.into());
                    }
                }
                Ok(CompactEvent::Done) => self.done = true,
                Err(e) => {
                    if let ErrorKind::Io(kind, msg) = &e.kind {
                        return Err(io::Error::new(*kind, msg.clone()));
                    }
                    self.failed = Some(e.clone());
                    return Err(e.into());
                }
            }
        }
        Ok(buf.len() - start)
    }

    /// Decode the next block into `self.out` or `self.deferred` (for `read`).
    fn fill_next_block(&mut self) -> io::Result<()> {
        loop {
            if let Some(e) = &self.failed {
                return Err(e.clone().into());
            }
            if self.at < self.out.len() || self.deferred.is_some() || self.done {
                return Ok(());
            }
            self.out.clear();
            self.at = 0;
            match self.scanner.next_compact(std::mem::take(&mut self.syms)) {
                Ok(CompactEvent::Block {
                    index,
                    bit,
                    symbols,
                    ..
                }) => {
                    match decode_routed_block_compact_or_defer(
                        &symbols,
                        self.kernels,
                        &mut self.scratch,
                        &mut self.out,
                    ) {
                        Ok(SeqBlock::Appended) => {}
                        Ok(SeqBlock::Deferred(d, from_rle)) => {
                            self.deferred = Some((d, from_rle));
                        }
                        Err(kind) => {
                            self.failed = Some(Error {
                                kind,
                                block: Some(index),
                                bit: Some(bit),
                            });
                        }
                    }
                    self.syms = symbols.syms;
                }
                Ok(CompactEvent::Done) => self.done = true,
                Err(e) => {
                    if let ErrorKind::Io(kind, msg) = &e.kind {
                        return Err(io::Error::new(*kind, msg.clone()));
                    }
                    self.failed = Some(e);
                }
            }
        }
    }

    /// Decode until a block's bytes are unread (`out[at..]`), or the end, or the error
    /// (for `BufRead::fill_buf`, expanding deferred blocks in bounded `DEFERRED_CHUNK` pieces).
    fn fill(&mut self) -> io::Result<()> {
        loop {
            if let Some(e) = &self.failed {
                return Err(e.clone().into());
            }
            if self.at < self.out.len() || self.done {
                return Ok(());
            }
            self.out.clear();
            self.at = 0;
            if let Some((d, from_rle)) = &mut self.deferred {
                let chunk = d.remaining().min(DEFERRED_CHUNK);
                self.out.resize(chunk, 0);
                let n = d.expand_into_slice(&mut self.out[..chunk]);
                self.out.truncate(n);
                if d.remaining() == 0 {
                    let from_rle = *from_rle;
                    if let Some((done, _)) = self.deferred.take() {
                        self.reclaim_deferred(done, from_rle);
                    }
                }
                if n > 0 {
                    return Ok(());
                }
                continue;
            }
            self.fill_next_block()?;
        }
    }
}

impl<R> Drop for BzReader<R> {
    fn drop(&mut self) {
        if let Inner::Par(p) = &mut self.inner {
            p.dec.cancel();
            if let Some(h) = p.feeder.take() {
                // (the feeder's next write fails once the decoder is cancelled; a feeder
                // blocked in its source's read is left to finish that read)
                if h.is_finished() {
                    let _ = h.join();
                }
            }
        }
    }
}

/// A `Read` as a scanner's input, held from the block being read on
struct ReadSource<R> {
    r: R,
    buf: Vec<u8>,
    base: u64,
    released: u64,
    eof: bool,
}

impl<R: Read> Source for ReadSource<R> {
    fn view(&mut self, from: u64, want: usize) -> Result<(&[u8], bool), ErrorKind> {
        while !self.eof && self.base + (self.buf.len() as u64) < from + want as u64 {
            let drop_n = (self.released - self.base) as usize;
            if drop_n >= COMPACT {
                self.buf.drain(..drop_n);
                self.base = self.released;
            }
            let len = self.buf.len();
            if len == 0 && self.buf.capacity() < CHUNK {
                // Allocator-zeroed pages (`calloc`): short inputs touch only the pages read.
                self.buf = vec![0u8; CHUNK];
            } else {
                self.buf.resize(len + CHUNK, 0);
            }
            match read_full(&mut self.r, &mut self.buf[len..]) {
                Ok(n) => {
                    self.buf.truncate(len + n);
                    self.eof = n < CHUNK;
                }
                Err(e) => {
                    self.buf.truncate(len);
                    return Err(ErrorKind::Io(e.kind(), e.to_string()));
                }
            }
        }
        let i = (from - self.base) as usize;
        Ok((self.buf.get(i..).unwrap_or(&[]), self.eof))
    }

    fn release(&mut self, upto: u64) {
        self.released = self.released.max(upto);
    }
}

/// A block of a .bz2, as `scan` finds it
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockSpan {
    /// counted from the input's first block, across its streams
    pub index: u64,
    /// its first bit (its header's magic) and its end (the next item's first bit)
    pub start_bit: u64,
    pub end_bit: u64,
    /// the CRC it stores, of its decoded bytes
    pub crc: u32,
    /// its stream, counted from 0, and that stream's level (1-9)
    pub stream: u64,
    pub level: u32,
}

/// The blocks of a .bz2 in memory, found by reading each block's header and Huffman
/// symbols (about a tenth of a decode's work; no block is decoded further, so no block
/// CRC is checked here, but each stream's combined CRC is checked against its blocks'
/// stored CRCs). Each span can then be decoded by `decode_blocks`, on any thread.
pub fn scan(data: &[u8]) -> Scan<'_> {
    Scan {
        scanner: Scanner::new(SliceSource(data)),
        syms: SymBuf::default(),
        done: false,
    }
}

pub struct Scan<'a> {
    scanner: Scanner<SliceSource<'a>>,
    syms: SymBuf,
    done: bool,
}

impl Iterator for Scan<'_> {
    type Item = Result<BlockSpan, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        match self.scanner.next_compact(std::mem::take(&mut self.syms)) {
            Ok(CompactEvent::Block {
                index,
                bit,
                end,
                stream,
                level,
                symbols,
            }) => {
                let span = BlockSpan {
                    index,
                    start_bit: bit,
                    end_bit: end,
                    crc: symbols.crc,
                    stream,
                    level,
                };
                self.syms = symbols.syms;
                Some(Ok(span))
            }
            Ok(CompactEvent::Done) => {
                self.done = true;
                None
            }
            Err(e) => {
                self.done = true;
                Some(Err(e))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn miri_sequential_default_cells_route() {
        // 1. libbzip2-generated periodic block: 240 bytes, two-symbol BWT (r = 2, n = 240,
        // r/n = 1/120 < 1/64): R_rec_sym routes straight to Cells without touching OpenCells.
        let cells_encoded: &[u8] = &[
            66, 90, 104, 57, 49, 65, 89, 38, 83, 89, 253, 139, 191, 147, 0, 0, 59, 129, 0, 48, 0,
            32, 0, 48, 128, 77, 70, 168, 106, 135, 23, 114, 69, 56, 80, 144, 253, 139, 191, 147,
        ];
        let cells_expected = b"ab".repeat(120);
        assert_eq!(crate::decode(cells_encoded).unwrap(), cells_expected);
        let mut reader = BzReader::with_kernels(cells_encoded, Kernels::scalar());
        let mut out = Vec::new();
        let mut buf = [0; 7];
        loop {
            let n = reader.read(&mut buf).unwrap();
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n]);
        }
        assert_eq!(out, cells_expected);
        let Inner::Seq(seq) = &reader.inner else {
            panic!("sequential reader")
        };
        assert_eq!(seq.scratch.open_blocks(), 0);
        assert_eq!(seq.scratch.open_opened(), 0);
        assert_eq!(seq.scratch.open_capped(), 0);
        assert_eq!(seq.scratch.cells_blocks(), 1);
        let counts = seq.scratch.cells_counts();
        assert_eq!(counts.sparse, 1, "{counts:?}");

        // 2. libbzip2-generated periodic block: 128 bytes, two-symbol BWT (r = 2, n = 128,
        // r/n = 1/64 in [1/64, 0.21) and syms < 32% of max_len): R_rec_sym routes to OpenCells.
        let open_encoded: &[u8] = &[
            66, 90, 104, 57, 49, 65, 89, 38, 83, 89, 35, 29, 169, 162, 0, 0, 31, 129, 0, 48, 0, 32,
            0, 48, 128, 42, 105, 1, 1, 197, 220, 145, 78, 20, 36, 8, 199, 106, 104, 128,
        ];
        let open_expected = b"ab".repeat(64);
        assert_eq!(crate::decode(open_encoded).unwrap(), open_expected);
        let mut open_reader = BzReader::with_kernels(open_encoded, Kernels::scalar());
        out.clear();
        open_reader.read_to_end(&mut out).unwrap();
        assert_eq!(out, open_expected);
        let Inner::Seq(seq) = &open_reader.inner else {
            panic!("sequential reader")
        };
        assert_eq!(seq.scratch.open_blocks(), 1);
        assert_eq!(seq.scratch.open_opened(), 1);
        assert_eq!(seq.scratch.cells_blocks(), 0);

        // 3. Same block with sym_open = false (default unrouted SeqRouted): routes to Cells and
        // exercises Cells' own admission and short-cycle writer under Miri.
        let mut sc = Scanner::new(SliceSource(open_encoded));
        let crate::stream::Event::Block { symbols, .. } = sc.next(Vec::new()).unwrap() else {
            panic!("expected block");
        };
        let mut s = Scratch::<crate::open::SeqRouted>::default();
        out.clear();
        crate::decode_block(&symbols, Kernels::scalar(), &mut s, &mut out).unwrap();
        assert_eq!(out, open_expected);
        assert_eq!(s.open_blocks(), 0);
        assert_eq!(s.cells_blocks(), 1);
        let counts = s.cells_counts();
        assert_eq!(counts.admitted, 1, "{counts:?}");
        assert_eq!(counts.short_cycles, 1, "{counts:?}");
    }
}

#[cfg(test)]
mod in_memory_tests {
    use super::*;

    fn bzip2(text: &[u8], level: &str) -> Vec<u8> {
        let mut c = std::process::Command::new("bzip2")
            .args(["-c", level])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("bzip2 on PATH");
        let mut stdin = c.stdin.take().unwrap();
        let input = text.to_vec();
        // (stdin written from its own thread: bzip2's output must be read meanwhile)
        let feed = std::thread::spawn(move || {
            use std::io::Write;
            stdin.write_all(&input).unwrap();
        });
        let out = c.wait_with_output().unwrap().stdout;
        feed.join().unwrap();
        out
    }

    /// Everything a reader gives, `step` bytes a `read` at most (0: through `fill_buf` and
    /// `consume`, whole blocks), and its error as text, if it ended in one
    fn drain<R: Read>(mut r: BzReader<R>, step: usize) -> (Vec<u8>, Option<String>) {
        let mut out = Vec::new();
        let mut buf = vec![0u8; step.max(1)];
        loop {
            let got = if step == 0 {
                r.fill_buf().map(|b| {
                    let n = b.len();
                    out.extend_from_slice(b);
                    n
                })
            } else {
                r.read(&mut buf)
                    .inspect(|&n| out.extend_from_slice(&buf[..n]))
            };
            match got {
                Ok(0) => return (out, None),
                Ok(n) => {
                    if step == 0 {
                        r.consume(n)
                    }
                }
                Err(e) => return (out, Some(format!("{:?}: {e}", e.kind()))),
            }
        }
    }

    /// The pool's reader gives production's reader's bytes and errors, at the same place, on
    /// whole, concatenated, small-block, trailing-garbage, truncated, bit-flipped and empty
    /// inputs, by `read`, by `fill_buf` and by `read_to_end`; and it runs the pool (no stream
    /// decoder) on an accepted input
    #[test]
    fn pool_reader_is_production_exact() {
        if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            return;
        }
        let text: Vec<u8> = (0..300_000u32)
            .flat_map(|i| format!("{} {}\n", i % 613, i.wrapping_mul(40_503) % 29).into_bytes())
            .collect();
        let enc = bzip2(&text, "-1");
        let enc9 = bzip2(&text[..70_000], "-9");
        let mut cases: Vec<(&str, Vec<u8>)> = vec![
            ("whole", enc.clone()),
            ("two streams", [enc.clone(), enc9.clone()].concat()),
            (
                "trailing garbage",
                [enc.clone(), b"not bzip2".to_vec()].concat(),
            ),
            ("trailing header", [enc.clone(), b"BZh9".to_vec()].concat()),
            ("truncated", enc[..enc.len() - 7].to_vec()),
            ("cut in a block", enc[..enc.len() / 2].to_vec()),
            ("empty", Vec::new()),
            ("header only", b"BZh9".to_vec()),
            ("empty stream", bzip2(b"", "-9")),
        ];
        for at in [40usize, 1_000, enc.len() / 3, enc.len() - 12] {
            let mut bad = enc.clone();
            bad[at] ^= 0x10;
            cases.push(("flipped", bad));
        }
        for (what, data) in &cases {
            for threads in [2, 10] {
                for step in [0usize, 1, 4096, 1 << 20] {
                    let want = drain(
                        BzReader::parallel(io::Cursor::new(data.clone()), threads),
                        step,
                    );
                    for workers in [1, 3, 9] {
                        let r =
                            BzReader::parallel_in_memory_as(data.clone(), threads, Some(workers));
                        assert!(r.parallel_decoder().is_none(), "{what}: the pool");
                        let got = drain(r, step);
                        assert_eq!(
                            got.1, want.1,
                            "{what} {threads}T {workers}w step {step}: error"
                        );
                        assert!(
                            got.0 == want.0,
                            "{what} {threads}T {workers}w step {step}: {} bytes against {}",
                            got.0.len(),
                            want.0.len()
                        );
                    }
                }
                let mut a = Vec::new();
                let ra =
                    BzReader::parallel(io::Cursor::new(data.clone()), threads).read_to_end(&mut a);
                let mut b = Vec::new();
                let rb = BzReader::parallel_in_memory_as(data.clone(), threads, Some(9))
                    .read_to_end(&mut b);
                assert_eq!(
                    ra.map_err(|e| e.to_string()),
                    rb.map_err(|e| e.to_string()),
                    "{what}: read_to_end"
                );
                assert!(a == b, "{what}: read_to_end bytes");
            }
        }
        // the accepted inputs decode to the text, by the pool
        let (out, err) = drain(BzReader::parallel_in_memory_as(enc.clone(), 10, Some(9)), 0);
        assert!(err.is_none() && out == text);
    }

    /// Dropped part way, with blocks still decoding: the workers stop and are joined
    #[test]
    fn pool_reader_drops_mid_stream() {
        if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            return;
        }
        let text: Vec<u8> = (0..400_000u32)
            .flat_map(|i| (i % 251).to_le_bytes())
            .collect();
        let enc = bzip2(&text, "-1");
        for read in [0usize, 1, 100_000, 1_000_000] {
            let mut r = BzReader::parallel_in_memory_as(enc.clone(), 10, Some(9));
            let mut buf = vec![0u8; read];
            r.read_exact(&mut buf).unwrap();
            assert!(buf[..] == text[..read]);
            drop(r);
        }
    }

    /// Off the measured cell, `parallel_in_memory` is `parallel`
    #[test]
    fn off_the_cell_it_is_parallel() {
        let enc = bzip2(b"hello hello hello", "-9");
        let mut r = BzReader::parallel_in_memory_as(enc.clone(), 4, None);
        assert!(
            r.parallel_decoder().is_some()
                || crate::parallel::composed_workers_here(4, Kernels::detect()).is_some()
        );
        let mut out = Vec::new();
        r.read_to_end(&mut out).unwrap();
        assert_eq!(out, b"hello hello hello");
        let r2 = BzReader::parallel_in_memory_as(enc, 2, None);
        assert!(r2.parallel_decoder().is_some());
    }
}
