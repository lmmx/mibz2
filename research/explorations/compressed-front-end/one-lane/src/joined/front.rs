//! What a worker keeps for the lane and the dense front, and how it runs them.
use super::dense::Dense;
use super::head::{self, GROUP};
use super::lanes::{run, End, Lane, Room};
use super::quick::Quick;
use super::{Job, Read};
use crate::block::{CompactSymbols, SymBuf};
use crate::runs::ranks::{self, Ranks};
use crate::Kernels;

/// Whether this processor, with the kernels asked for, runs the lane and the dense front
pub(super) fn able(k: Kernels) -> bool {
    k.avx2
        && std::is_x86_feature_detected!("avx2")
        && std::is_x86_feature_detected!("bmi1")
        && std::is_x86_feature_detected!("bmi2")
        && std::is_x86_feature_detected!("lzcnt")
        && std::is_x86_feature_detected!("popcnt")
}

/// The most groups of symbols that a block may have which the decoder can use. Each symbol but the last is a row or more, of which there are at most as many
/// as its level says; and each is a bit or more, of those before the next candidate. A header may ask for the room of ten such blocks, and then the
/// lane reads this much of it: the block has an end by then, or the shipped reader says what is wrong with it.
fn groups(job: &Job<'_>) -> usize {
    let rows = 100_000 * job.level as usize + 1;
    let bits = usize::try_from(job.until.saturating_sub(job.bit)).unwrap_or(usize::MAX);
    rows.min(bits).div_ceil(GROUP)
}

/// A worker's tables, runs and queues' books. To have one is to have the features (`new`)
pub(crate) struct Front {
    room: Option<Room>,
    quick: Quick,
    dense: Dense,
}

impl Front {
    pub(crate) fn new(k: Kernels) -> Option<Self> {
        able(k).then(|| Front {
            room: None,
            quick: Quick::default(),
            dense: Dense::default(),
        })
    }

    /// The block of `job`, its symbols in `syms`; or `syms` back for a block that the lane does not take, whatever the reason: the shipped
    /// reader is then to be asked from its first bit
    pub(crate) fn read(&mut self, job: Job<'_>, syms: SymBuf) -> Result<Read, SymBuf> {
        let mut room = self.room.take().unwrap_or_default();
        let (list, trees) = (&mut room.list, &mut room.trees[..]);
        let trees = trees.try_into().expect("a room's tables");
        // SAFETY: the features `read` is compiled for were found when `self` was made
        let head = unsafe { head::read(job.data, job.bit, job.level, groups(&job), list, trees, &mut self.quick) };
        let Some(h) = head else {
            tally!(Header);
            self.room = Some(room);
            return Err(syms);
        };
        // SAFETY: the features were found when `self` was made; `h` and `room` are as `head::read` has just made them of this input
        let mut l = unsafe { Lane::new(job.data, &h, room, syms.bytes, syms.pos256) };
        // SAFETY: from `new` above, and nobody has touched it since
        let end = unsafe { run(&mut l) };
        self.room = Some(l.room);
        let syms = SymBuf { bytes: l.out, pos256: l.pos256 };
        match end {
            // (the lane reads zeros past the input's end, and leaves it to its caller to see that a block needed them)
            End::Whole(bit) if bit <= job.data.len() as u64 * 8 => {
                tally!(Lane);
                let b = CompactSymbols {
                    crc: h.crc,
                    orig_ptr: h.orig_ptr,
                    seq_to_unseq: h.seq,
                    syms,
                    eob: (h.alpha - 1) as u16,
                    max_len: h.max_len,
                };
                Ok((b, bit))
            }
            _ => {
                tally!(Bad);
                Err(syms)
            }
        }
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

    /// (test only) how many entries the list of runs has room for
    #[cfg(test)]
    pub(super) fn listed(&self) -> usize {
        self.room.as_ref().map_or(0, |r| r.list.capacity())
    }

    /// (test only) the ways of the dense front that few blocks ask for, for every block
    #[cfg(test)]
    pub(super) fn dense_way(&mut self, way: super::dense::Way) {
        self.dense.way = way;
    }
}
