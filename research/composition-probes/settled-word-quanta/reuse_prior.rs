        // All hit positions and letters passed the existing guards.
        // A nonsingleton predecessor has the invalid raw ID u32::MAX.
        let hit = o.rle_meta.hits[i];
        if orig_code == last_code
            && hit.j == last_position
            && (last_count == 0 || hit.letter == last_letter)
            && (i + 1 == nhits || o.rle_meta.hits[i + 1].row != hit.row)
        {
            final_n = final_n + last_count - 1;
            if final_n > 2 * n {
                decline_reason = 6;
                break;
            }
            // No intervening append. The last physical entry is still
            // the first member of this run, including after an alias.
            let new_code = o.lens.len() - 1;
            o.rle_meta.revert.push((x, e));
            o.edges[x] = ((new_code as u32) << bits) | (e & mask);
            i += 1;
            continue;
        }
// SQ_AFTER
        if i == first + 1 {
            last_code = orig_code;
            last_position = hit.j;
            last_letter = hit.letter;
            last_count = elen + 1 - wlen;
        } else {
            last_code = u32::MAX;
        }
