//! The front end of a full block for `placed::contiguous`: its Huffman symbols by a lookup loop of our own (`lanes`), with tables built by
//! `fast`, and what the rank constructor reads by `dense`, most of it in one loop with the lookups (`fused`). All leave what the shipped
//! stages leave, and they never say what is wrong with a block: one whose symbols the lane does not take ends the attempt, and the decoder
//! behind it reads the file from its first bit; one that the dense front does not take goes to the records front, as from the shipped one.
//!
//! x86-64 Linux with AVX2, BMI1, BMI2, LZCNT and POPCNT; elsewhere `Front::new` gives none and the pool is the shipped one.
use crate::block::CompactSymbols;

/// The compressed bits from which a block counts as full. On the files looked at a block has either under 5,000 bits, what a writer
/// that flushes leaves between two full blocks, or over 200,000. The distance to the next candidate stands for the block's length: a
/// false candidate inside a block cuts it short, and makes the whole attempt fail wherever it stands.
pub(crate) const FULL: u64 = 1 << 16;

/// A block to read: the input, the block's first bit, a bit that it ends before if it is sound, and its stream's level
#[derive(Clone, Copy)]
#[allow(dead_code)] // (where there is no lane nobody reads one)
pub(crate) struct Job<'d> {
    pub(crate) data: &'d [u8],
    pub(crate) bit: u64,
    pub(crate) until: u64,
    pub(crate) level: u32,
}

/// Whether the header at `bit` says that its block has all 256 byte values. Only such a block has a symbol 256, and the lane then wants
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

/// Where a block's front goes, if it is made while the block is read. What is in them is lost
#[allow(dead_code)] // (where there is no lane nobody writes there)
pub(crate) struct Place<'a> {
    /// the buffer that `Front::front` is given
    pub(crate) queues: &'a mut Vec<u8>,
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    pub(crate) ranks: &'a mut crate::runs::ranks::Ranks,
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
    mod fused;
    mod head;
    mod lanes;
    mod layout;
    mod quick;
    #[cfg(test)]
    mod closed;
    #[cfg(test)]
    mod made;
    #[cfg(test)]
    mod tests;
    #[allow(clippy::precedence)]
    mod tree;
    pub(crate) use front::Front;
}

elsewhere! {
    pub(crate) use none::Front;
    /// The same where the lane cannot run
    mod none {
        use super::{Job, Place, Read};
        use crate::block::SymBuf;
        use crate::Kernels;

        /// None can be made
        pub(crate) enum Front {}

        impl Front {
            pub(crate) fn able(_: Kernels) -> bool {
                false
            }

            pub(crate) fn new(_: Kernels) -> Option<Self> {
                None
            }

            #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
            pub(crate) fn strip_words(_: usize) -> usize {
                0
            }

            pub(crate) fn read(
                &mut self,
                _: Job<'_>,
                _: SymBuf,
                _: Place<'_>,
            ) -> Result<Read, SymBuf> {
                match *self {}
            }

            #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
            pub(crate) fn read_lazy<F>(
                &mut self,
                _: Job<'_>,
                _: SymBuf,
                _: &mut crate::runs::ranks::Ranks,
                _: &mut Option<Vec<u8>>,
                _: F,
            ) -> Result<Read, SymBuf>
            where
                F: FnMut(usize, &mut crate::runs::ranks::Ranks) -> Option<Vec<u8>>,
            {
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
        Tiny: "tiny blocks behind one for the shipped reader, for it too",
        Lane: "read by a lane",
        Wide: "blocks with all 256 byte values, for the shipped reader",
        Header: "lane: header not taken",
        Bad: "lane: symbols not taken",
        Reread: "shipped stage: sound",
        Asked: "shipped stage: asked",
        Dense: "dense front: taken",
        Begun: "dense front: begun beside the lane",
        Beside: "dense front: taken, and made beside the lane",
        NotAdmitted: "dense front: not admitted by header and tables",
        Declined: "dense front: declined",
        Differs: "dense front: the shipped rank front says otherwise",
        Same: "dense front: all that a constructor may read is as the shipped rank front leaves it",
        FewRows: "ranks: under 65,536 rows",
        NoRanks: "ranks: constructor declined",
        Built: "ranks: constructor took it",
    }
    static COUNTS: [AtomicU64; NAMES.len()] = [const { AtomicU64::new(0) }; NAMES.len()];

    pub(crate) fn add(s: Site) {
        COUNTS[s as usize].fetch_add(1, Relaxed);
    }

    /// The counts since the last call
    pub fn take() -> Vec<(&'static str, u64)> {
        let counts = NAMES.iter().zip(&COUNTS).map(|(&n, c)| (n, c));
        counts.map(|(n, c)| (n, c.swap(0, Relaxed))).collect()
    }
}
