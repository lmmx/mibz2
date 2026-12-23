#[inline(never)]
pub(crate) fn bucket(
    b: &crate::block::CompactSymbols,
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
    _k: Kernels,
) -> Result<usize, ErrorKind> {
    let max = b.max_len;
    ll.clear();
    ll.reserve(max);
    *counts = [0; 256];
    let bytes = &b.syms.bytes;
    let mut q = Queue::init(&b.seq_to_unseq);
    let (mut run, mut weight) = (0u32, 1u32);
    macro_rules! flush {
        () => {
            if run != 0 {
                let len = ll.len() + run as usize;
                if len > max {
                    return Err(ErrorKind::BlockTooLong);
                }
                counts[q.head as usize] += run;
                ll.resize(len, q.head);
                run = 0;
                weight = 1;
            }
        };
    }
    macro_rules! literal {
        ($rank:expr) => {
            flush!();
            if ll.len() >= max {
                return Err(ErrorKind::BlockTooLong);
            }
            let c = q.shift($rank);
            counts[c as usize] += 1;
            ll.push(c);
        };
    }
    macro_rules! part {
        ($seq:expr) => {
            for &s in $seq {
                if s <= 1 {
                    if weight >= MAX_RUN_WEIGHT {
                        return Err(ErrorKind::RunTooLong);
                    }
                    run += (s as u32 + 1) * weight;
                    weight <<= 1;
                    continue;
                }
                literal!(s - 1);
            }
        };
    }
    let mut cur = 0usize;
    for &p in &b.syms.pos256 {
        let pi = p as usize;
        if pi >= bytes.len() || pi < cur {
            return Err(ErrorKind::Internal("unsorted pos256".into()));
        }
        part!(&bytes[cur..pi]);
        literal!(255);
        cur = pi + 1;
    }
    part!(&bytes[cur..]);
    flush!();
    Ok(ll.len())
}
