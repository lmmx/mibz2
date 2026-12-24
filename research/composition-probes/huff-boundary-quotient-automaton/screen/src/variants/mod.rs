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
pub mod b; pub use b::{b23, b34, b45, b46, s34, o23, o34, o35, o46, o56};
