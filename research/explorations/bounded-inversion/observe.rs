        // Additional statistics only, at the existing SmallDec pre-RLE1 cut.
        {
            let mut border = vec![0; n];
            for i in 1..n {
                let mut j = border[i - 1];
                while j > 0 && pre[j] != pre[i] {
                    j = border[j - 1];
                }
                border[i] = j + usize::from(pre[j] == pre[i]);
            }
            // Upper bound on hits by filling the residence budget shortest gap first.
            fn compulsory(hist: &[usize], requests: usize, slots: usize) -> usize {
                let mut budget = slots * (requests - 1);
                let mut need = requests;
                for (gap, &cnt) in hist.iter().enumerate().skip(1) {
                    let use_hits = cnt.min(budget / gap);
                    budget -= use_hits * gap;
                    need -= use_hits;
                }
                need
            }
            let mut last = vec![None; n.div_ceil(16)];
            let mut gaps = vec![0; n];
            let mut row = orig;
            for j in 0..n {
                if let Some(i) = last[row / 16].replace(j) {
                    gaps[j - i] += 1;
                }
                row = psi[row] as usize;
            }
            assert_eq!(orb_len, n);
            let word = |x: &[u8]| u64::from_le_bytes(x.try_into().unwrap());
            let mut source: HashSet<_> = ll.chunks_exact(8).map(word).collect();
            source.extend([0, n as u64, orig as u64]);
            if n % 8 != 0 {
                let mut tail = [0; 8];
                tail[..n % 8].copy_from_slice(&ll[n / 8 * 8..]);
                source.insert(word(&tail));
            }
            let mut seen = std::collections::HashMap::new();
            let mut reg = vec![0; n / 8];
            let mut requests = 0;
            for value in pre.chunks_exact(8).map(word).filter(|x| !source.contains(x)) {
                if let Some(i) = seen.insert(value, requests) {
                    reg[requests - i] += 1;
                }
                requests += 1;
            }
            println!("ROW\t{blk_idx}\t{n}\t{}\t{}\t{orb_len}\t{}\t{lz_l}\t{lz_c}\t{}\t{}\t{}\t{}\t{}\t{}",
                runs.len(), counts.iter().filter(|&&x| x != 0).count(), border[n - 1],
                er.max_word_len, seen.len(), compulsory(&reg, requests, 16),
                compulsory(&gaps, n, 512), compulsory(&gaps, n, 4096),
                compulsory(&gaps, n, 32768));
        }
