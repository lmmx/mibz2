//! In-memory consumer experiment. Compiled privately inside an archive of
//! the pinned parent by build.sh. Only capture runs during graph construction.
#![forbid(unsafe_code)]

use super::out_tail_tour::{spell_program_page, Arena, SettleOutcome};
use super::{Kernel, INLINE, LONG};
use crate::{
    block::CompactSymbols,
    crc, mtf, rle, runs,
    stream::{CompactEvent, Scanner, SliceSource},
    Kernels,
};
use std::{cell::RefCell, hint::black_box, time::Instant};

#[path = "settle.rs"]
mod settle;
use settle::{Phase, Shift, Summary};

const N: usize = 96;
const Q: usize = 32;
const WIDE: bool = cfg!(feature = "chase-wide-const-bits");

struct Graph {
    links: Vec<u32>,
    root: usize,
    bits: u32,
    slots: Vec<[u8; INLINE]>,
    widths: Vec<u8>,
    long: Vec<u8>,
    n: usize,
    crc: u32,
}

thread_local! { static CURRENT: RefCell<Option<Graph>> = const { RefCell::new(None) }; }

// Called once per selected block, immediately before the parent's tour.
pub(super) fn capture(kernel: &Kernel, m: u32, mark: u32, bits: u32, n: usize) {
    assert!(kernel.predecessor.is_none() && kernel.extra.is_empty());
    let g = Graph {
        links: kernel.edges[..m as usize].to_vec(),
        root: mark as usize,
        bits,
        slots: kernel.inline16.clone(),
        widths: kernel.lens.clone(),
        long: kernel.spelling.clone(),
        n,
        crc: 0,
    };
    CURRENT.with(|c| assert!(c.replace(Some(g)).is_none()));
}

impl Graph {
    // Check every precondition of both existing A1 safe entry points,
    // including sentinel separation and dictionary bounds, before timing.
    fn validate(&self) {
        let m = self.links.len();
        assert!(m >= N && self.root < m && m <= self.n && self.n <= 900_000);
        assert!((1..=20).contains(&self.bits) && m <= 1 << self.bits);
        assert_eq!(self.widths.len(), self.slots.len());
        assert!(self.widths.len() <= self.stop() as usize);
        let mut lengths = Vec::new();
        for (code, (&width, slot)) in self.widths.iter().zip(&self.slots).enumerate() {
            if code < 256 {
                assert_eq!((width, slot[0]), (1, code as u8));
            }
            let length = if width == LONG {
                super::long_word(slot, &self.long).len()
            } else {
                assert!((1..=INLINE).contains(&(width as usize)));
                width as usize
            };
            lengths.push(length);
        }
        let mask = (1 << self.bits) - 1;
        let mut seen = vec![false; m];
        let mut p = self.root;
        let mut size = 0;
        for _ in 0..m {
            assert!(!std::mem::replace(&mut seen[p], true));
            let e = self.links[p];
            size += lengths[(e >> self.bits) as usize];
            p = (e & mask) as usize;
        }
        assert_eq!((p, size), (self.root, self.n));
    }

    fn stop(&self) -> u32 {
        (u32::MAX >> self.bits).min(u16::MAX.into())
    }

    fn spell(&self, s: &mut Buffer, codes: &[[u8; 2]], k: Kernels) {
        // Only real codes reach here. The sentinel is stripped at the first
        // hit within the batch. The graph is checked once before replay.
        loop {
            if let Some(written) = spell_program_page(
                codes.as_flattened(),
                &mut s.raw[s.len..],
                &self.slots,
                &self.widths,
                &self.long,
                k.avx2,
            ) {
                s.len += written;
                return;
            }
            let next = (2 * s.raw.len()).max(4096).min(self.n + INLINE);
            assert!(next > s.raw.len());
            s.raw.resize(next, 0);
        }
    }
}

#[derive(Default)]
struct Buffer {
    raw: Vec<u8>,
    len: usize,
}

#[derive(Default)]
struct Slot {
    lane: usize,
    bytes: std::ops::Range<usize>,
    action: Summary,
}

#[derive(Default)]
struct Profile {
    prepare: u128,
    join: u128,
}

struct Lanes {
    parts: [Slot; N],
    buffers: [Buffer; N],
    profile: Profile,
    expanded: Vec<u8>,
    shift: Shift,
}

impl Lanes {
    fn new() -> Self {
        Self {
            parts: std::array::from_fn(|_| Slot::default()),
            buffers: std::array::from_fn(|_| Buffer::default()),
            profile: Profile::default(),
            expanded: Vec::new(),
            shift: Shift::new(),
        }
    }

    fn settle<const POOL: bool>(
        &mut self,
        b: &Graph,
        links: &mut [u32],
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> u32 {
        match (WIDE, b.bits) {
            (true, 17) => self.chase::<12, POOL>(b, links, 17, out, k),
            (true, 18) => self.chase::<12, POOL>(b, links, 18, out, k),
            _ => self.chase::<8, POOL>(b, links, b.bits, out, k),
        }
    }

    #[inline(always)]
    fn chase<const L: usize, const POOL: bool>(
        &mut self,
        b: &Graph,
        links: &mut [u32],
        bits: u32,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> u32 {
        let m = links.len();
        let mask = (1 << bits) - 1;
        let stop = b.stop();
        self.expanded.clear();
        let initial: [u32; N] = std::array::from_fn(|i| {
            self.buffers[i].len = 0;
            let a = (b.root + i * m / N) % m;
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let mut owner: [usize; L] = std::array::from_fn(|i| i);
        let mut state: [u32; L] = std::array::from_fn(|i| initial[i]);
        let mut batch = [[[0u8; 2]; Q]; L];
        let mut follower = [N; N];
        let mut start = [0; L];
        let (mut next, mut complete, mut taken) = (L, 0, 0);
        while complete < N {
            // As on A1, the self-loop at an anchor pads the quantum with
            // sentinels. Never persist this bounded register/stack batch.
            for i in 0..Q {
                for j in 0..L {
                    let x = state[j];
                    batch[j][i] = ((x >> bits) as u16).to_le_bytes();
                    state[j] = links[(x & mask) as usize];
                }
            }
            for j in 0..L {
                let id = owner[j];
                if id == N {
                    continue;
                }
                let done = state[j] >> bits == stop;
                let len = if done {
                    batch[j]
                        .iter()
                        .position(|&x| u16::from_le_bytes(x) == stop as u16)
                        .unwrap_or(Q)
                } else {
                    Q
                };
                taken += len;
                assert!(len > 0 && taken <= m);
                let lane = if POOL { j } else { id };
                let s = &mut self.buffers[lane];
                b.spell(s, &batch[j][..len], k);
                if done {
                    // Finish immediately, before knowing its text predecessor.
                    let t = POOL.then(Instant::now);
                    let slot = &mut self.parts[id];
                    slot.lane = lane;
                    slot.bytes = start[j]..s.len;
                    slot.action
                        .prepare(&s.raw[slot.bytes.clone()], &mut self.expanded, k);
                    if POOL {
                        start[j] = s.len;
                    }
                    if let Some(t) = t {
                        self.profile.prepare += t.elapsed().as_nanos();
                    }
                    let offset = ((state[j] & mask) as usize + m - b.root) % m;
                    let dst = (offset * N).div_ceil(m);
                    assert!(dst < N && dst * m / N == offset);
                    follower[id] = dst;
                    complete += 1;
                    owner[j] = next;
                    if next < N {
                        state[j] = initial[next];
                        next += 1;
                    }
                }
            }
        }
        assert_eq!(taken, m);
        let join_start = POOL.then(Instant::now);
        let mut phase = Phase::default();
        let mut reg = !0;
        out.clear();
        let mut id = 0;
        for _ in 0..N {
            let part = &self.parts[id];
            let bytes = &self.buffers[part.lane].raw[part.bytes.clone()];
            part.action.join(
                bytes,
                &mut reg,
                &mut phase,
                out,
                &self.expanded,
                &self.shift,
            );
            id = std::mem::replace(&mut follower[id], N);
        }
        assert_eq!(id, 0);
        assert!(!phase.pending());
        if let Some(t) = join_start {
            self.profile.join += t.elapsed().as_nanos();
        }
        !reg
    }
}

#[derive(Default)]
struct Control {
    tour: Arena,
    runs: Vec<rle::Run>,
}

impl Control {
    fn settle(&mut self, b: &Graph, links: &mut [u32], out: &mut Vec<u8>, k: Kernels) -> u32 {
        match self.tour.try_walk_settle(
            links,
            true,
            b.root as u32,
            b.bits,
            &b.slots,
            &b.widths,
            &b.long,
            b.n,
            out,
            &mut self.runs,
            k,
        ) {
            SettleOutcome::Finished(crc) => crc,
            _ => panic!("A1 declined the graph"),
        }
    }
}

fn reference(b: &CompactSymbols, k: Kernels) -> Vec<u8> {
    let mut ll = Vec::new();
    let mut counts = [0; 256];
    let n = mtf::mtf_compact(b, &mut ll, &mut counts, k).unwrap();
    let mut sum = 0;
    for c in &mut counts {
        let x = *c;
        *c = sum;
        sum += x;
    }
    let mut psi = vec![0; n];
    for (i, &x) in ll.iter().enumerate() {
        let at = &mut counts[x as usize];
        psi[*at as usize] = i;
        *at += 1;
    }
    let mut p = b.orig_ptr as usize;
    let mut raw = Vec::with_capacity(n);
    for _ in 0..n {
        p = psi[p];
        raw.push(ll[p]);
    }
    let mut data = Vec::new();
    rle::unrle(&raw, &mut data, k).unwrap();
    assert_eq!(crc::crc32(&data, k), b.crc);
    data
}

#[derive(Default)]
struct Bench {
    blocks: Vec<Graph>,
    control: Control,
    links: Vec<u32>,
    out: Vec<u8>,
}

impl Bench {
    fn load<const POOL: bool>(&mut self, lanes: &mut Lanes, k: Kernels) {
        let bytes = std::fs::read(std::env::args().nth(1).expect("give wikidata.bz2")).unwrap();
        let mut scanner = Scanner::new(SliceSource(&bytes));
        let mut ids = include_str!("../../cost-map/results/block-costs.tsv")
            .lines()
            .skip(1);
        let mut syms = Default::default();
        let mut runs = runs::Runs::default();
        let mut kernel = Kernel::default();
        let mut rle = Vec::new();
        let (mut wide, mut visits, mut spelled, mut placed, mut replay, mut whole, mut dirty) =
            (0, 0, 0, 0, 0, 0, 0);
        while let CompactEvent::Block {
            index, symbols: b, ..
        } = scanner.next_compact(std::mem::take(&mut syms)).unwrap()
        {
            let fields: Vec<_> = ids.next().unwrap().split('\t').collect();
            let get = |i: usize| fields[i].parse::<usize>().unwrap();
            assert_eq!(get(0), index as usize);
            if get(1) == 1 {
                let n = runs::split16::try_front_split16_compact(&b, &mut runs, k).unwrap();
                assert_eq!(n, Some(get(2)), "parent route {index}");
                assert!(runs.split.use_rank);
                let golden = reference(&b, k);
                let result = kernel.try_run_split_with_settle(
                    &runs.split,
                    n.unwrap(),
                    b.orig_ptr,
                    &mut self.out,
                    &mut rle,
                    k,
                );
                assert_eq!(result, Some(Ok(b.crc)), "A1 {index}");
                assert_eq!(self.out.as_slice(), golden, "A1 text {index}");
                let mut g = CURRENT.with(|c| c.take().unwrap());
                g.crc = b.crc;
                g.validate();
                assert_eq!(g.links.len(), get(6));
                assert_eq!(golden.len(), get(3));
                for trial in [false, true] {
                    self.links.clone_from(&g.links);
                    self.out.resize(g.n + INLINE, 0);
                    let hash = if trial {
                        lanes.settle::<POOL>(&g, &mut self.links, &mut self.out, k)
                    } else {
                        self.control.settle(&g, &mut self.links, &mut self.out, k)
                    };
                    assert_eq!(hash, b.crc, "CRC {index}, trial {trial}");
                    assert_eq!(
                        self.out.len(),
                        golden.len(),
                        "length {index}, trial {trial}"
                    );
                    assert!(self.out == golden, "text {index}, trial {trial}");
                }
                wide += usize::from(WIDE && matches!(g.bits, 17 | 18));
                visits += g.links.len();
                spelled += g.n;
                placed += self.out.len();
                dirty += lanes.expanded.len();
                for s in &lanes.parts {
                    replay += s.action.head;
                    whole += usize::from(s.action.head == s.bytes.len());
                }
                assert_eq!(
                    lanes.parts.iter().map(|s| s.bytes.len()).sum::<usize>(),
                    g.n
                );
                self.blocks.push(g);
            }
            syms = b.syms;
        }
        assert!(ids.next().is_none());
        assert_eq!(self.blocks.len(), 233);
        let scratch = lanes
            .buffers
            .iter()
            .map(|s| s.raw.capacity())
            .sum::<usize>()
            + lanes.expanded.capacity()
            + std::mem::size_of::<Lanes>();
        eprintln!("checked={} wide={} visits={} spelled={} placed={} replay={} full_replays={} dirty={} scratch={}",
            self.blocks.len(),wide,visits,spelled,placed,replay,whole,dirty,scratch);
    }

    fn sweep<const POOL: bool>(
        &mut self,
        lanes: &mut Lanes,
        k: Kernels,
        trial: bool,
        offset: usize,
    ) -> u128 {
        let mut ns = 0;
        for i in 0..self.blocks.len() {
            let g = &self.blocks[(i + offset) % self.blocks.len()];
            // Simulate a newly wired graph in the same hot work buffers.
            // Both arms can overwrite links, both start with a full out.
            self.links.clone_from(&g.links);
            self.out.resize(g.n + INLINE, 0);
            let t = Instant::now();
            let hash = if trial {
                lanes.settle::<POOL>(g, &mut self.links, &mut self.out, k)
            } else {
                self.control.settle(g, &mut self.links, &mut self.out, k)
            };
            black_box((hash, &self.out));
            ns += t.elapsed().as_nanos();
            assert_eq!(hash, g.crc);
        }
        ns
    }
}

pub fn driver() {
    let flag = std::env::args().nth(2);
    if matches!(flag.as_deref(), Some("--pool" | "--profile")) {
        measure::<true>(flag.as_deref() == Some("--profile"));
    } else {
        measure::<false>(flag.as_deref() == Some("--time"));
    }
}

fn measure<const POOL: bool>(time: bool) {
    let mut bench = Bench::default();
    let mut lanes = Lanes::new();
    let k = Kernels::detect();
    bench.load::<POOL>(&mut lanes, k);
    if !time {
        return;
    }
    for first in [false, true] {
        for trial in [first, !first] {
            bench.sweep::<POOL>(&mut lanes, k, trial, 0);
        }
    }
    let extra = if POOL { "\tprepare_ns\tjoin_ns" } else { "" };
    println!("round\tfirst\tparent_ns\tlanes_ns{extra}");
    for i in 0..11 {
        let first = i % 2 == 1;
        let mut times = [0; 2];
        lanes.profile = Profile::default();
        for trial in [first, !first] {
            times[trial as usize] = bench.sweep::<POOL>(&mut lanes, k, trial, 37 * i);
        }
        let extra = if POOL {
            format!("\t{}\t{}", lanes.profile.prepare, lanes.profile.join)
        } else {
            String::new()
        };
        println!(
            "{}\t{}\t{}\t{}{extra}",
            i,
            if first { "lanes" } else { "parent" },
            times[0],
            times[1]
        );
    }
}
