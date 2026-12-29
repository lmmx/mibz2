// Offline descriptor and traffic arithmetic only. No candidate byte copies.
use std::env;
type Row = [usize; 6];
fn vector(k: usize) -> usize {
    if k <= 32 { 32 } else { 32 * (k / 32 + 1) }
}
fn replay(id: usize, h: Row, events: &[Row], slots: usize, threshold: usize, side: usize) {
    let [_, limit, end, failed, steps, live] = h;
    let mut offsets = vec![usize::MAX; limit + 1];
    for (i, o) in offsets[..256].iter_mut().enumerate() {
        *o = i;
    }
    let mut tickets = vec![0usize; 2 * slots];
    let (mut stock, mut cursor, mut credit) = (256, 256, 0);
    let (mut base, mut free, mut donated, mut logical, mut used) = (0, 0, 0, 0, 0);
    let (mut cold, mut tails, mut probes, mut hits, mut issues, mut evicted) = (0, 0, 0, 0, 0, 0);
    let (mut identities, mut rejects, mut left_hits, mut escaped) = (0, 0, 0, 0);
    let mut refused = 0;
    for (step, &[a, m, b, n, aw, bw]) in events.iter().enumerate() {
        if m == 0 || n == 0 {
            identities += 1;
            continue;
        }
        let sum = m + n;
        let prefix = if sum >= 8191 { 4 } else { 0 };
        if stock + sum + prefix > limit {
            assert_eq!(step + 1, events.len());
            refused = 1;
            break;
        }
        let pa = offsets[a];
        let pb = offsets[b];
        assert!(pa + m <= cursor && pb + n <= cursor);
        let dst = stock + prefix;
        stock = dst + sum;
        base += vector(m) + vector(n);
        let mut start = cursor + prefix;
        if m.max(n) > 32 {
            cold += 1;
            escaped += usize::from(prefix > 0);
            let oracle = if aw < bw {
                m
            } else if bw < aw {
                n
            } else {
                m.max(n)
            };
            if oracle > 32 {
                free += vector(oracle);
            }
            if prefix == 0 && m > 32 && pa + m == cursor {
                start = pa;
                tails += 1;
                logical += m;
                donated += vector(m);
                credit += m;
                cursor += n;
            } else {
                let mut hit = false;
                if slots > 0 && prefix == 0 && m.min(n) <= 32 {
                    let left = n > 32;
                    let (p, k, u) = if left { (pb, n, m) } else { (pa, m, n) };
                    let index = (p >> 5) % slots + usize::from(left) * slots;
                    probes += 1;
                    if tickets[index] == (k << 19) | p {
                        tickets[index] = 0;
                        hits += 1;
                        left_hits += usize::from(left);
                        start = if left { p - u } else { p };
                        used += u;
                        logical += k;
                        donated += vector(k);
                        credit += sum;
                        hit = true;
                    }
                }
                if !hit {
                    if slots > 0 && prefix == 0 && sum >= threshold {
                        if credit >= 32 {
                            let left = match side {
                                0 => false,
                                1 => true,
                                2 => m < n,
                                3 => m >= n,
                                _ => unreachable!(),
                            };
                            cursor += 32;
                            credit -= 32;
                            if left {
                                start += 32
                            }
                            let index = (start >> 5) % slots + usize::from(left) * slots;
                            evicted += usize::from(tickets[index] != 0);
                            tickets[index] = (sum << 19) | start;
                            issues += 1;
                        } else {
                            rejects += 1
                        }
                    }
                    cursor += prefix + sum;
                }
            }
        } else {
            cursor += sum
        }
        assert_eq!(cursor + credit, stock);
        assert!(start >= 256 && start + sum <= cursor && cursor <= limit);
        offsets[dst] = start;
    }
    assert_eq!((stock, refused), (end, failed));
    assert_eq!(logical + used, credit + 32 * issues);
    let expired = tickets.iter().filter(|&&k| k != 0).count();
    assert_eq!(issues, hits + evicted + expired);
    let wasted = 32 * issues - used;
    let writes = 8 * slots + 4 * (issues + hits);
    let reads = 4 * probes;
    let tests = cold
        + if slots == 0 {
            0
        } else {
            2 * (cold - tails) - hits
        };
    let ops = tests + probes + issues + hits + (tails + hits + issues) + slots / 4;
    if failed != 0 {
        donated = 0
    }
    let score = donated as i64 - (writes + reads + wasted) as i64;
    let balance = (donated / 16) as i64 - ops as i64;
    for v in [
        id,
        slots,
        threshold,
        side,
        steps,
        live / 2,
        identities,
        events.len() - identities - refused,
        failed,
        stock,
        cursor,
        base,
        free,
        cold,
        escaped,
        tails,
        probes,
        hits,
        left_hits,
        issues,
        evicted,
        expired,
        rejects,
        logical,
        used,
        donated,
        writes,
        reads,
        wasted,
        tests,
        ops,
    ] {
        print!("{v},");
    }
    println!("{score},{balance}");
}
fn main() {
    let data = std::fs::read(env::args().nth(1).unwrap()).unwrap();
    assert_eq!(data.len() % 24, 0);
    let rows: Vec<Row> = data
        .chunks_exact(24)
        .map(|r| {
            std::array::from_fn(|i| {
                u32::from_le_bytes(r[4 * i..4 * i + 4].try_into().unwrap()) as usize
            })
        })
        .collect();
    let mut rest = &rows[..];
    let mut id = 0;
    println!(
        "id,N,T,side,steps,live,identity,puts,failed,stock,cursor,B,free,cold,escape,tails,probes,hits,prepend,issued,evicted,expired,rejected,logical,used,D,M,R,W,tests,ops,S,A"
    );
    while let Some((&header, next)) = rest.split_first() {
        let (events, after) = next.split_at(header[0]);
        rest = after;
        replay(id, header, events, 0, 0, 0);
        for slots in [16, 128] {
            for t in [33, 96, 256] {
                for side in 0..4 {
                    replay(id, header, events, slots, t, side);
                }
            }
        }
        id += 1;
    }
    assert!(id >= 25);
}
