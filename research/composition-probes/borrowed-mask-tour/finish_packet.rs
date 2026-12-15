                let mut bytes = bytes.ok()?;
                let mut crc = crc;
                let mut end = end;
                let mut count = 1;
                if paired {
                    // A guessed successor cannot change parse boundaries.
                    // Keep the first scanner view bound over the entire pair.
                    if end != self.cands[i + 1] {
                        return None;
                    }
                    let (CompactItem::Block(tail), _) = block::read_item_compact_with_scratch(
                        &mut br, level, std::mem::take(&mut syms), &mut scan,
                    ).ok()? else {return None;};
                    if br.overran() || !small_tail(&tail.syms.bytes) {
                        return None;
                    }
                    end = br.bit_pos();
                    let checked = crate::decode_block_compact(&tail, k, &mut scratch, &mut bytes).ok()?;
                    crc = crc.rotate_left(1) ^ checked;
                    syms = tail.syms;
                    count = 2;
                }
                Some(Done {
                    end,
                    level,
                    bytes,
                    crc,
                    count,
                    worker,
                })
