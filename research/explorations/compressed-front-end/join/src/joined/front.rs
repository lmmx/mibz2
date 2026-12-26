//! What a worker keeps for the lanes and the dense front, and how it runs them.
use super::dense::Dense;
use super::head::{self, Head};
use super::lanes::{run, End, Lane, Room};
use super::quick::Quick;
use super::{Job, Read, LANES};
use crate::block::{CompactSymbols, SymBuf};
use crate::runs::ranks::{self, Ranks};
use crate::Kernels;

/// Whether this processor, with the kernels asked for, runs the lanes and the dense front
pub(crate) fn able(k: Kernels) -> bool {
    k.avx2
        && std::is_x86_feature_detected!("avx2")
        && std::is_x86_feature_detected!("bmi1")
        && std::is_x86_feature_detected!("bmi2")
        && std::is_x86_feature_detected!("lzcnt")
        && std::is_x86_feature_detected!("popcnt")
}

/// A worker's tables, runs and queues' books. To have one is to have the features (`new`)
pub(crate) struct Front {
    rooms: Vec<Room>,
    quick: Quick,
    dense: Dense,
}

impl Front {
    pub(crate) fn new(k: Kernels) -> Option<Self> {
        able(k).then(|| Front {
            rooms: Vec::new(),
            quick: Quick::default(),
            dense: Dense::default(),
        })
    }

    /// The blocks of `jobs`, at most `LANES`, in one loop. `None` for a block that the lanes do not take, whatever the reason; the shipped
    /// reader is then to be asked from its first bit. One block's `None` leaves the other's as it would be alone. The symbols go into
    /// buffers from `pool`, which gets those of a block not taken back.
    pub(crate) fn read(&mut self, jobs: &[Job<'_>], pool: &mut Vec<SymBuf>) -> [Option<Read>; LANES] {
        assert!(jobs.len() <= LANES);
        self.rooms.resize_with(self.rooms.len().max(jobs.len()), Room::default);
        let mut heads: [Option<Head>; LANES] = Default::default();
        let mut live: Vec<Lane<'_>> = Vec::with_capacity(LANES);
        // which job each lane has
        let mut of = [0; LANES];
        for (j, job) in jobs.iter().enumerate() {
            if all_bytes(job.data, job.bit) {
                tally!(Wide);
                continue;
            }
            let mut room = self.rooms.pop().expect("a room a job");
            let (list, trees) = (&mut room.list[..], &mut room.trees[..]);
            // SAFETY: the features `read` is compiled for were found when `self` was made
            let head = unsafe {
                head::read(
                    job.data,
                    job.bit,
                    job.level,
                    list.try_into().expect("a list's length"),
                    trees.try_into().expect("a room's tables"),
                    &mut self.quick,
                )
            };
            match &head {
                Some(h) => {
                    let s = pool.pop().unwrap_or_default();
                    of[live.len()] = j;
                    live.push(Lane::new(job.data, h, room, s.bytes, s.pos256));
                }
                None => {
                    tally!(Header);
                    self.rooms.push(room);
                }
            }
            heads[j] = head;
        }
        let mut got: [Option<Read>; LANES] = Default::default();
        while !live.is_empty() {
            // (until one lane or more has ended: those left go on alone)
            run(&mut live);
            for n in (0..live.len()).rev() {
                let Some(end) = live[n].end else { continue };
                let l = live.swap_remove(n);
                let j = of[n];
                of[n] = of[live.len()];
                self.rooms.push(l.room);
                let syms = SymBuf { bytes: l.out, pos256: l.pos256 };
                // (a lane reads zeros past the input's end, and leaves it to its caller to see that a block needed them)
                let inside = l.d.len() as u64 * 8;
                match (end, heads[j].take()) {
                    (End::Whole(bit), Some(h)) if bit <= inside => {
                        tally!(Lane);
                        let b = CompactSymbols {
                            crc: h.crc,
                            orig_ptr: h.orig_ptr,
                            seq_to_unseq: h.seq,
                            syms,
                            eob: (h.alpha - 1) as u16,
                            max_len: h.max_len,
                        };
                        got[j] = Some((b, bit));
                    }
                    _ => {
                        tally!(Bad);
                        pool.push(syms);
                    }
                }
            }
        }
        got
    }

    /// `runs::ranks::try_front` by the dense front: the block's rows once its queues are in `out` and `r` is filled as that function fills
    /// it, or `None`, where it says `None` too: the records front decides.
    pub(crate) fn front(&mut self, b: &CompactSymbols, r: &mut Ranks, out: &mut Vec<u8>, k: Kernels) -> Option<usize> {
        if !ranks::admits(b, k) {
            tally!(NotAdmitted);
            return None;
        }
        // SAFETY: the features `attempt` is compiled for were found when `self` was made, and the block is admitted
        let rows = unsafe { self.dense.attempt(b, r, out) };
        #[cfg(join_census)]
        {
            if rows.is_some() {
                tally!(Dense);
            } else {
                tally!(Declined);
            }
            let (mut shipped, mut queues) = (Ranks::default(), Vec::new());
            if ranks::try_front(b, &mut shipped, &mut queues, k, false) != rows {
                tally!(Differs);
            }
        }
        rows
    }

    /// (test only) the ways of the dense front that few blocks ask for, for every block
    #[cfg(test)]
    pub(super) fn dense_way(&mut self, way: super::dense::Way) {
        self.dense.way = way;
    }
}

/// Whether the header at `bit` says that its block has all 256 byte values. Only such a block has a symbol 256, and then a lane wants
/// room for as many places of it as there may be symbols, 3.6 MB; the shipped reader takes room as it finds them. So those blocks are its.
fn all_bytes(d: &[u8], bit: u64) -> bool {
    // after the magic, the CRC and the origin: 16 bits of which sixteens there are, and 16 for each
    let (from, to) = (bit + 48 + 32 + 25, bit + 48 + 32 + 25 + 272);
    let (a, b) = ((from / 8) as usize, (to / 8) as usize);
    let Some(d) = d.get(a..=b) else { return false };
    let (first, last) = (255u8 >> (from % 8), !(255u8 >> (to % 8)));
    let n = d.len() - 1;
    d[0] & first == first && d[n] & last == last && d[1..n].iter().all(|&x| x == 255)
}

#[cfg(test)]
pub(super) use all_bytes as has_all_bytes;
