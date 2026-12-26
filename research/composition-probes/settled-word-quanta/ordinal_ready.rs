pub(super) fn prepare(p: &mut Program, k: Kernels) -> bool {
    count("prepare", 1);
    if !k.avx2()
        || !k.clmul()
        || p.slots.len() != p.widths.len()
        || p.sq_first != crate::open::sq_layout::SLOTS
        || p.sq_first > p.slots.len()
        || p.sq_packed.len() != crate::open::sq_layout::PACKED
    {
        return false;
    }
    if group::FIXED {
        p.sq_heads.clear();
        if p.sq_heads
            .try_reserve_exact(p.slots.len() - p.sq_first)
            .is_err()
        {
            return false;
        }
    }
    let tape = p.long.len();
    if p.long.try_reserve_exact(PAD).is_err() {
        return false;
    }
    p.long.resize(tape + PAD, 0);
    for (slot, &width) in p.slots[p.sq_first..]
        .iter_mut()
        .zip(&p.widths[p.sq_first..])
    {
        if width != LONG {
            // Every such suffix entry has already been redirected. The
            // original slot remains live for the scalar route.
            if group::FIXED {
                p.sq_heads.push(group::Front {
                    bytes: [0; HEAD],
                    n: 0,
                });
                count("unused_heads", 1);
            }
            continue;
        }
        let (first, end) = extent(slot);
        let Some(bytes) = p.long[..tape].get(first..end) else {
            return false;
        };
        let n = bytes.len();
        if !(17..=MAX_WORD).contains(&n) {
            count("word_decline", 1);
            return false;
        }
        if group::FIXED {
            // The final initialized pad guarantees even the last 17 B
            // record has HEAD readable bytes. Only n bytes commit.
            let head = p.long[first..first + HEAD].try_into().unwrap();
            p.sq_heads.push(group::Front {
                bytes: head,
                n: n as u16,
            });
            count("made_heads", 1);
        }
        if n > HEAD {
            let z = fold::seed(bytes, k);
            slot[8..].copy_from_slice(&z.to_le_bytes());
        }
    }
    count("ready", 1);
    true
}
