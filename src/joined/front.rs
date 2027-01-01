//! What a worker keeps for the lane and the dense front, and how it runs them.
use super::dense::Dense;
use super::head::{self, Head};
use super::lanes::{run, trees, End, Lane};
use super::quick::Quick;
use super::tree::Tree;
use super::{Job, Place, Read, FULL};
use crate::block::{CompactSymbols, SymBuf};
use crate::runs::ranks::{self, Ranks};
use crate::Kernels;

/// Whether the front will be asked for the block of `h`, and may take it, as far as its header says: what `runs::takes_runs_compact` and
/// `ranks::admits` ask of the number of symbols, where `most` stands for it, the most that the selectors allow. They themselves are asked
/// when the block has ended. A block left out here for nothing is one whose front is made after the lane; one let in for nothing costs the
/// work.
fn perhaps(h: &Head, most: usize) -> bool {
    let share = most.saturating_add(1).saturating_mul(100);
    // (under 32% of the rows that it may have, and so under the 75% that the first asks for; and one for every 25 rows)
    share < h.max_len.saturating_mul(32) && most.saturating_mul(25) >= h.max_len
}

/// A block whose front `read` has made: which, and where, and what `front` is to say of it
struct Made {
    of: Of,
    rows: usize,
}

/// A block and the place of its front, by their addresses
#[derive(PartialEq)]
struct Of {
    syms: (usize, usize),
    crc: u32,
    orig_ptr: u32,
    queues: (usize, usize),
    ranks: usize,
}

impl Of {
    fn new(b: &CompactSymbols, r: &Ranks, out: &[u8]) -> Of {
        let of = |x: &[u8]| (x.as_ptr() as usize, x.len());
        Of {
            syms: of(&b.syms.bytes),
            crc: b.crc,
            orig_ptr: b.orig_ptr,
            queues: of(out),
            ranks: std::ptr::from_ref(r) as usize,
        }
    }
}

/// A worker's tables and queues' books. To have one is to have the features (`new`)
pub(crate) struct Front {
    /// (empty while a lane has them)
    trees: Vec<Tree>,
    quick: Quick,
    dense: Dense,
    /// the last block read, if its front was made with it and has not been asked for
    made: Option<Made>,
    /// (test only) blocks whose front was begun with the lane, and those whose front `front` handed over
    #[cfg(test)]
    pub(super) begun: usize,
    #[cfg(test)]
    pub(crate) handed: usize,
}

impl Front {
    /// Whether this processor, with the kernels asked for, runs the lane and the dense front
    pub(crate) fn able(k: Kernels) -> bool {
        k.avx2
            && std::is_x86_feature_detected!("avx2")
            && std::is_x86_feature_detected!("bmi1")
            && std::is_x86_feature_detected!("bmi2")
            && std::is_x86_feature_detected!("lzcnt")
            && std::is_x86_feature_detected!("popcnt")
    }

    pub(crate) fn new(k: Kernels) -> Option<Self> {
        Self::able(k).then(|| Front {
            trees: trees(),
            quick: Quick::default(),
            dense: Dense::default(),
            made: None,
            #[cfg(test)]
            begun: 0,
            #[cfg(test)]
            handed: 0,
        })
    }

    /// Required `ranks.strips` capacity (in `u32` words) for `Dense::beside` at `max_len`.
    pub(crate) fn strip_words(max_len: usize) -> usize {
        Dense::strip_words(max_len)
    }

    /// The block of `job`, its symbols in `syms`; or `syms` back for a block that the lane does not take, whatever the reason: no
    /// sound one is known
    ///
    /// A full block's front is made meanwhile, in `to`, where queues and strips both fit and the header does not speak
    /// against it. `front` then hands it over, if it is asked for this block next with the same places. Whatever was in them is lost,
    /// whether a front is made or not.
    pub(crate) fn read(
        &mut self,
        job: Job<'_>,
        syms: SymBuf,
        to: Place<'_>,
    ) -> Result<Read, SymBuf> {
        let Place { ranks, queues } = to;
        self.read_with(job, syms, ranks, |_, _| Some(queues))
    }

    /// Like [`Front::read`], but borrows/allocates `queues` (and reserves `ranks.strips`) lazily
    /// only after `head::read` succeeds and `perhaps(&h, l.most)` accepts the block. Non-Open
    /// blocks (such as `text`) never touch `queues` or `ranks.strips`, while still using the fast
    /// Huffman lane.
    pub(crate) fn read_lazy<F>(
        &mut self,
        job: Job<'_>,
        syms: SymBuf,
        ranks: &mut Ranks,
        queues_slot: &mut Option<Vec<u8>>,
        mut take_queues: F,
    ) -> Result<Read, SymBuf>
    where
        F: FnMut(usize, &mut Ranks) -> Option<Vec<u8>>,
    {
        self.read_with(job, syms, ranks, |max_len, r| {
            if queues_slot.is_none() {
                *queues_slot = take_queues(max_len, r);
            }
            queues_slot.as_mut()
        })
    }

    fn read_with<'q, F>(
        &mut self,
        job: Job<'_>,
        mut syms: SymBuf,
        r: &mut Ranks,
        get_queues: F,
    ) -> Result<Read, SymBuf>
    where
        F: FnOnce(usize, &mut Ranks) -> Option<&'q mut Vec<u8>>,
    {
        self.made = None;
        let trees = self.trees.as_mut_slice();
        let trees = trees.try_into().expect("the tables");
        // SAFETY: the features `read` is compiled for were found when `self` was made
        let head = unsafe {
            head::read(
                job.data,
                job.bit,
                job.until,
                job.level,
                &mut syms.bytes,
                trees,
                &mut self.quick,
            )
        };
        let Some(h) = head else {
            tally!(Header);
            return Err(syms);
        };
        let trees = std::mem::take(&mut self.trees);
        // SAFETY: the features were found when `self` was made; `h`, the tables and the buffer are as `head::read` has just made them of this input
        let mut l = unsafe { Lane::new(job.data, &h, trees, syms.bytes, syms.pos256) };
        let mut made_queues: Option<(usize, usize)> = None;
        let rows = if job.until.saturating_sub(job.bit) >= FULL && perhaps(&h, l.most) {
            if let Some(queues) = get_queues(h.max_len, r) {
                if self.dense.has_room(h.max_len, queues, r.strips.capacity()) {
                    tally!(Begun);
                    #[cfg(test)]
                    {
                        self.begun += 1;
                    }
                    // SAFETY: the features were found when `self` was made; the lane is from `new` above, for the block of `h`
                    let rows = unsafe { self.dense.beside(&h, &mut l, r, queues) };
                    made_queues = Some((queues.as_ptr() as usize, queues.len()));
                    rows
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };
        // SAFETY: from `new` above, and only `beside` has touched it since, which leaves it so that it goes on, or ended
        let end = unsafe { run(&mut l) };
        self.trees = l.trees;
        let syms = SymBuf {
            bytes: l.out,
            pos256: l.pos256,
        };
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
                // (anything else drops what the front has done: the block goes on as if it had never begun)
                self.made = rows.zip(made_queues).map(|(rows, queues)| Made {
                    of: Of {
                        syms: (b.syms.bytes.as_ptr() as usize, b.syms.bytes.len()),
                        crc: b.crc,
                        orig_ptr: b.orig_ptr,
                        queues,
                        ranks: std::ptr::from_ref(r) as usize,
                    },
                    rows,
                });
                Ok((b, bit))
            }
            _ => {
                tally!(Bad);
                Err(syms)
            }
        }
    }

    /// `runs::ranks::try_front` by the dense front, unless `read` has it already: the block's rows once its queues are in `out` and `r` is
    /// filled as that function fills it, or `None`, where it says `None` too: the records front decides.
    pub(crate) fn front(
        &mut self,
        b: &CompactSymbols,
        r: &mut Ranks,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> Option<usize> {
        let made = self.made.take();
        if !ranks::admits(b, k) {
            tally!(NotAdmitted);
            return None;
        }
        let rows = match made {
            Some(m) if m.of == Of::new(b, r, out) => {
                tally!(Beside);
                #[cfg(test)]
                {
                    self.handed += 1;
                }
                Some(m.rows)
            }
            // SAFETY: the features `attempt` is compiled for were found when `self` was made, and the block is admitted
            _ => unsafe { self.dense.attempt(b, r, out) },
        };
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

    /// (test only) whether the front of the last block is made and has not been asked for
    #[cfg(test)]
    pub(super) fn has_made(&self) -> bool {
        self.made.is_some()
    }

    /// (test only) whether chunks ran out for the last front that was begun
    #[cfg(test)]
    pub(super) fn spent(&self) -> bool {
        self.dense.spent()
    }

    /// (test only) the slots that it ended with
    #[cfg(test)]
    pub(super) fn slots(&self) -> usize {
        self.dense.slots()
    }

    /// (test only) the ways of the dense front that few blocks ask for, for every block
    #[cfg(test)]
    pub(super) fn dense_way(&mut self, way: super::dense::Way) {
        self.dense.way = way;
    }
}
