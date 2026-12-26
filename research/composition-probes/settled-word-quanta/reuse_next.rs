        // Validation and ordering are complete. The original ID never
        // refers to an appended entry. Every later row is still pristine.
        let width = i - first;
        if width == 1 {
            let pattern = o.rle_meta.hits[first];
            // Replacing one source byte by zero bytes has no letter.
            let deletion = elen + 1 == wlen;
            while i < nhits && remaining > 0 {
                let hit = o.rle_meta.hits[i];
                let target = hit.row as usize;
                let old = o.edges[target];
                if old >> bits != orig_code
                    || hit.j != pattern.j
                    || (!deletion && hit.letter != pattern.letter)
                    || (i + 1 < nhits && o.rle_meta.hits[i + 1].row == hit.row)
                {
                    break;
                }
                // The identical word passed every edit_buf bound before.
                // The running block length still needs its own check.
                final_n = final_n + elen - wlen;
                if final_n > 2 * n {
                    decline_reason = 6;
                    break 'edits;
                }
                remaining -= 1;
                o.rle_meta.revert.push((target, old));
                o.edges[target] = ((new_code as u32) << bits) | (old & mask);
                i += 1;
            }
        } else if SQ_FULL {
            // The first completed command owns the template. Verify all
            // operations and both ends of the prospective row first.
            'again: while remaining > 0 && i <= nhits - width {
                let row = o.rle_meta.hits[i].row;
                let target = row as usize;
                let old = o.edges[target];
                let end = i + width;
                if old >> bits != orig_code || (end < nhits && o.rle_meta.hits[end].row == row) {
                    break;
                }
                let hits = &o.rle_meta.hits;
                for (&p, &q) in hits[first..first + width].iter().zip(&hits[i..end]) {
                    if q.row != row || p.j != q.j || p.letter != q.letter {
                        break 'again;
                    }
                }
                final_n = final_n + elen - wlen;
                if final_n > 2 * n {
                    decline_reason = 6;
                    break 'edits;
                }
                remaining -= 1;
                o.rle_meta.revert.push((target, old));
                o.edges[target] = ((new_code as u32) << bits) | (old & mask);
                i = end;
            }
        }
