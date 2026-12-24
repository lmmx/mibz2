//! The arms' kernels. `a` calls the verbatim `Huff::decode_run`.
pub mod a {
    use crate::a::bits::Reg;
    use crate::a::huff::{Huff, Patches, SymSink, CHUNK_LEN};
    use crate::a::ErrorKind;
    #[inline(always)]
    pub fn kernel<S: SymSink>(t: &Huff, r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, ck: &mut usize, syms: &mut S, target: usize) -> Result<bool, ErrorKind> {
        t.decode_run(r, data, chunk, patches, ck, syms, target)
    }
}
pub mod v6;
pub mod w1;
pub mod w2;
pub mod w3;
pub mod w3a { pub use super::w3::kernel_a05 as kernel; }
pub mod w3b { pub use super::w3::kernel_a10 as kernel; }
pub mod w3c { pub use super::w3::kernel_a15 as kernel; }
pub mod w3o { pub use super::w3::kernel_o as kernel; }
pub mod w3r { pub use super::w3::kernel_r as kernel; }
pub mod w4;
pub mod w4w { pub use super::w4::kernel_w1 as kernel; }
pub mod w4a { pub use super::w4::kernel_a05 as kernel; }
pub mod w4b { pub use super::w4::kernel_a10 as kernel; }
pub mod w4c { pub use super::w4::kernel_a15 as kernel; }
pub mod w4o { pub use super::w4::kernel_o as kernel; }
