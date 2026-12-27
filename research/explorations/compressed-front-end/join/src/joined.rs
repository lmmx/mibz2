//! The front end of a full block for `placed::contiguous`: its Huffman symbols by one lane or by two over two blocks (`lanes`), with
//! tables built by `fast`, and what the rank constructor reads by `dense`. All three leave what the shipped stages leave, and whatever
//! they do not take goes the shipped way from its first bit: they never decide what is wrong with a block.
//!
//! x86-64 Linux with AVX2, BMI1, BMI2, LZCNT and POPCNT; elsewhere `able` is false and the pool is the shipped one.
use crate::block::CompactSymbols;

/// The blocks whose symbols are read in one loop, 1 or 2. With 1 no blocks are paired
pub(crate) const LANES: usize = 2;
const _: () = assert!(LANES == 1 || LANES == 2);

/// A block to read: the input, the block's first bit, a bit that it ends before if it is sound, and its stream's level
#[derive(Clone, Copy)]
#[allow(dead_code)] // (where there are no lanes nobody reads one)
pub(crate) struct Job<'d> {
    pub(crate) data: &'d [u8],
    pub(crate) bit: u64,
    pub(crate) until: u64,
    pub(crate) level: u32,
}

/// Whether the header at `bit` says that its block has all 256 byte values. Only such a block has a symbol 256, and a lane then wants
/// room for as many places of it as there may be symbols, 3.6 MB; the shipped reader takes room as it finds them. So the pool leaves
/// those blocks to that reader.
pub(crate) fn all_bytes(d: &[u8], bit: u64) -> bool {
    // after the magic, the CRC and the origin: 16 bits of which sixteens there are, and 16 for each
    let from = bit.saturating_add(48 + 32 + 25);
    let to = from.saturating_add(272);
    let Some(d) = d.get((from / 8) as usize..=(to / 8) as usize) else {
        return false;
    };
    let (first, last) = (255u8 >> (from % 8), !(255u8 >> (to % 8)));
    let n = d.len() - 1;
    d[0] & first == first && d[n] & last == last && d[1..n].iter().all(|&x| x == 255)
}

/// A block's symbols as the shipped reader leaves them, and the bit after the block
pub(crate) type Read = (CompactSymbols, u64);

macro_rules! here {
    ($($item:item)*) => {
        $(#[cfg(all(feature = "front-ranks", target_arch = "x86_64", target_pointer_width = "64", target_os = "linux", not(miri)))] $item)*
    };
}
macro_rules! elsewhere {
    ($($item:item)*) => {
        $(#[cfg(not(all(feature = "front-ranks", target_arch = "x86_64", target_pointer_width = "64", target_os = "linux", not(miri))))] $item)*
    };
}

// Which way every block went, for the checks: nothing without `--cfg join_census`
macro_rules! tally {
    ($s:ident) => {
        #[cfg(join_census)]
        crate::joined::census::add(crate::joined::census::Site::$s);
    };
}
pub(crate) use tally;

here! {
    #[allow(clippy::int_plus_one, clippy::pointers_in_nomem_asm_block, clippy::too_many_arguments)]
    mod dense;
    #[allow(clippy::precedence)]
    mod fast;
    mod front;
    mod head;
    mod lanes;
    mod layout;
    mod quick;
    #[cfg(test)]
    mod made;
    #[cfg(test)]
    mod tests;
    #[allow(clippy::precedence)]
    mod tree;
    pub(crate) use front::{able, Front};
}

elsewhere! {
    pub(crate) use none::{able, Front};
    /// The same names where the lanes cannot run
    mod none {
        use super::{Job, Read, LANES};
        use crate::block::SymBuf;
        use crate::Kernels;

        /// None can be made
        pub(crate) enum Front {}

        pub(crate) fn able(_: Kernels) -> bool {
            false
        }

        impl Front {
            pub(crate) fn new(_: Kernels) -> Option<Self> {
                None
            }

            pub(crate) fn read(&mut self, _: &[Job<'_>], _: &mut Vec<SymBuf>) -> [Option<Read>; LANES] {
                match *self {}
            }

            #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
            pub(crate) fn front(
                &mut self,
                _: &crate::block::CompactSymbols,
                _: &mut crate::runs::ranks::Ranks,
                _: &mut Vec<u8>,
                _: Kernels,
            ) -> Option<usize> {
                match *self {}
            }
        }
    }
}

/// How many blocks went each way (`--cfg join_census`)
#[cfg(join_census)]
pub mod census {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    macro_rules! sites {
        ($($name:ident: $what:literal,)*) => {
            #[derive(Clone, Copy)]
            #[allow(dead_code)]
            pub(crate) enum Site { $($name),* }
            const NAMES: &[&str] = &[$($what),*];
        };
    }
    sites! {
        Pair: "claims of two full blocks",
        Alone: "claims of one full block",
        Tiny: "claims of one tiny block",
        Inside: "tiny blocks inside a claim of two",
        Lane: "read by a lane",
        Wide: "blocks with all 256 byte values, for the shipped reader",
        Header: "lane: header not taken",
        Bad: "lane: symbols not taken",
        Reread: "shipped stage: sound",
        Asked: "shipped stage: asked",
        Dense: "dense front: taken",
        NotAdmitted: "dense front: not admitted by header and tables",
        Declined: "dense front: declined",
        Differs: "dense front: the shipped rank front says otherwise",
        Same: "dense front: all that a constructor may read is as the shipped rank front leaves it",
        FewRows: "ranks: under 65,536 rows",
        NoRanks: "ranks: constructor declined",
        Built: "ranks: constructor took it",
        Held: "claims while tiny blocks that wait hold too much, and count",
    }
    static COUNTS: [AtomicU64; NAMES.len()] = [const { AtomicU64::new(0) }; NAMES.len()];

    static MOST: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn add(s: Site) {
        COUNTS[s as usize].fetch_add(1, Relaxed);
    }

    /// What tiny blocks that wait hold, in bytes a worker
    pub(crate) fn most(held: usize) {
        MOST.fetch_max(held as u64, Relaxed);
    }

    /// The counts since the last call
    pub fn take() -> Vec<(&'static str, u64)> {
        let counts = NAMES.iter().zip(&COUNTS).map(|(&n, c)| (n, c));
        let most = ("bytes a worker, the most that tiny blocks held which waited and did not count", &MOST);
        counts.chain([most]).map(|(n, c)| (n, c.swap(0, Relaxed))).collect()
    }
}
