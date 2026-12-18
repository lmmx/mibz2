/// Keep discovery fixed at two proposers for these fixed-budget probes.
/// The two explicit counts exclude the caller, which reconciles the chain.
/// Candidate discovery ends before decode or placement threads are started.
pub fn slots(data: &[u8], decoders: usize, copiers: usize) -> Result<(Vec<u8>, bool), Error> {
    assert!((2..=4).contains(&decoders) && copiers <= 2);
    let mut shape = whole::Shape::for_input(data.len());
    shape.copiers = copiers;
    let route = dispatch_list(data, 2, true)
        .and_then(|jobs| assemble(data, decoders, jobs, shape));
    match route {
        Some(out) => Ok((out, true)),
        None => crate::decode_parallel(data, decoders).map(|out| (out, false)),
    }
}
