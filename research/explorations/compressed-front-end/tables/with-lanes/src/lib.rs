//! The fast builder as the lanes' `Build` (`../lanes/src/tree.rs`), for its `Tree` as it stands. It takes every set of lengths that
//! the trait allows, over-subscribed ones too, at the same price, so nothing goes to the lanes' slow builder `Plain`.
use cfe_lanes::tree::{Build, Tree, LEN_AT, MAX_ALPHA, SUB, SUB_AT};
use cfe_tables::{fast::Maker, fast::Parts, Lane, Layout, Lens, BLOCK, ROOT, SPARE};

pub struct Quick {
    maker: Maker,
    lens: Lens,
}

impl Default for Quick {
    fn default() -> Quick {
        Quick { maker: Maker::new().expect("AVX2, BMI1, BMI2 and LZCNT"), lens: Lens::default() }
    }
}

// What `Parts` asks for. Past the root's end lie `len`'s 256 bytes, which are written after it; past `perm`'s 28 bytes that
// begin with `min`, `alpha` and `used`: the first two are written after it, `used`, the header reader's, is put back.
const _: () = assert!(LEN_AT == 4 * ROOT && SUB_AT >= 4 * (ROOT + BLOCK));
const _: () = assert!(Lane::FIRST_CELL + Lane::CELLS + SPARE <= SUB);
const _: () = assert!(std::mem::offset_of!(Tree, perm) + 2 * MAX_ALPHA.next_multiple_of(16) <= std::mem::size_of::<Tree>());

// SAFETY: `parts` writes every root entry and every second-level cell that one leads to, as `Tree` wants them (`main.rs`
// compares them with `Plain`'s); `len` is the lengths themselves
unsafe impl Build for Quick {
    const STRAIGHT: bool = true;
    #[inline(never)]
    fn build(&mut self, lens: &[u8], t: &mut Tree) {
        self.lens.0[..lens.len()].copy_from_slice(lens);
        let used = t.used;
        let all: *mut Tree = t;
        // SAFETY: the assertions above, and one pointer to the whole of `t`
        let made = unsafe {
            let p = Parts {
                root: all.cast(),
                sub: all.cast::<u8>().add(SUB_AT).cast(),
                lens: all.cast::<u8>().add(LEN_AT),
                limit: (&raw mut (*all).limit).cast(),
                base: (&raw mut (*all).base).cast(),
                perm: all.cast::<u8>().add(std::mem::offset_of!(Tree, perm)).cast(),
            };
            self.maker.parts::<Lane>(p, &self.lens, lens.len(), true, true)
        };
        // (as `Plain` panics)
        let made = made.expect("lengths of 1 to 20");
        (t.min, t.alpha, t.used) = (made.min, lens.len() as u32, used);
    }
}
