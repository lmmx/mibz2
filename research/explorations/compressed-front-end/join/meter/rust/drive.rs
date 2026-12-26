
/// Meter: the production pool with one worker over the blocks at `bits`, into `out`; `meter::arm` says
/// which of them count. The output's length if the pool went to the end and found the file sound.
#[doc(hidden)]
pub fn meter_drive(data: &[u8], bits: &[u64], from: usize, to: usize, out: &mut [u8]) -> Option<usize> {
    let mut decode = Decode::new(data, bits, 1)?;
    let size = out.len();
    crate::meter::arm(from, to);
    let st = decode.epoch(State::fresh(bits.len()).rebind(out))?;
    (st.need == 0).then_some(size - st.tail.len())
}

/// Meter: what the pool would be given
#[doc(hidden)]
pub fn meter_bits(data: &[u8]) -> Vec<u64> {
    candidates(data, 1).expect("candidates")
}
