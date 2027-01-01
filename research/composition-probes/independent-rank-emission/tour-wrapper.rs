// The driver supplies only specimens checked by Block::read, including
// every successor, label, width and long range on the single rooted lap.
#[derive(Default)]
pub(crate) struct Direct(out_tail_tour::Arena);
impl Direct {
    #[forbid(unsafe_code)]
    pub(crate) fn emit(
        &mut self,
        b: &crate::specimen::Block,
        links: &mut [u32],
        dst: &mut [u8],
        k: crate::Kernels,
    ) -> u32 {
        self.0
            .try_direct_crc(
                links,
                b.root as u32,
                b.bits as u32,
                &b.slots,
                &b.lens,
                &b.long,
                dst,
                k,
            )
            .unwrap()
    }
}
