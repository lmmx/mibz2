//! M oracle. Compressed solver uses one cursor and a stack of active
//! right boundaries. Dense owner and predecessor are diagnostic controls.
use super::Run;
#[derive(Clone, Copy)]
struct Act {
    end: u32,
    delta: u32,
    letter: Option<u8>,
}
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct Count {
    steps: u32,
    leaves: u32,
    positive: u32,
    eq: u32,
    live: u32,
    push: u32,
    resume: u32,
    saved: u32,
    tape: u32,
    flat: u32,
    top: u32,
    deep: u32,
    area: u32,
    seed: u32,
    crossing: u32,
    internal: u32,
    miss: u32,
    mass: u32,
}
fn census<const SHARP: bool>(
    g: &[(u32, u32)],
    owner: &[u32],
    a: &[Act],
    pred: &[u32],
    mark: u32,
) -> Count {
    let mut stats = Count::default();
    let mut stack = Vec::new();
    let mut text = Vec::new();
    let n = owner.len() as u32;
    let mut x = g[0].0;
    let mut j = 0;
    let mut end = g.last().unwrap().1;
    let mut delta = 0u32;
    let mut ret = mark;
    loop {
        let z = a[owner[ret as usize] as usize];
        ret = ret.wrapping_add(z.delta);
        if z.letter.is_none() {
            break;
        }
        stats.seed += 1;
        assert!(stats.seed <= n)
    }
    let mut adj = 0;
    while x < n {
        let q = x.wrapping_add(delta);
        let y = a[owner[q as usize] as usize];
        let last = x + (y.end - q);
        if last < end {
            stack.push((end, delta, text.len()));
            stats.push += 1;
            stats.top = stats.top.max(stack.len() as u32);
            end = if SHARP {
                pred[(last - 1) as usize] + 1
            } else {
                last
            };
            assert!(end > x);
        }
        delta = delta.wrapping_add(y.delta);
        if let Some(c) = y.letter {
            text.push(c);
            stats.steps += 1;
            continue;
        }
        let d = text.len() as u32;
        stats.leaves += 1;
        stats.tape += d;
        stats.positive += u32::from(d > 0);
        let start = stats.eq;
        loop {
            let hi = g[j].1.min(end);
            let w = hi - x;
            let to = x.wrapping_add(delta);
            if !SHARP {
                let mut h = x;
                let mut limit = g[j].1 - x;
                for &c in &text {
                    let r = a[owner[h as usize] as usize];
                    assert_eq!(r.letter, Some(c));
                    limit = limit.min(r.end - h);
                    h = h.wrapping_add(r.delta);
                }
                let r = a[owner[h as usize] as usize];
                assert_eq!(r.letter, None);
                limit = limit.min(r.end - h);
                assert_eq!((h.wrapping_add(r.delta), limit), (to, w));
            }
            stats.mass += w * (d + 1);
            stats.eq += 1;
            stats.live += u32::from(d > 0);
            stats.flat += d;
            if d >= 16 {
                stats.deep += w;
                stats.area += w * (d + 1)
            }
            if to <= ret && ret < to + w {
                adj += 1;
                if stats.seed > 0 {
                    if d >= 16 {
                        stats.deep -= 1;
                        stats.area -= d + 1
                    }
                    for l in [stats.seed, d + 1 - stats.seed] {
                        if l > 16 {
                            stats.deep += 1;
                            stats.area += l
                        }
                    }
                }
            }
            if hi == g[j].1 {
                j += 1;
                x = g.get(j).map_or(n, |w| w.0)
            } else {
                x = hi
            }
            if x >= end {
                break;
            }
        }
        if stats.eq > start + 1 {
            stats.crossing += 1;
            stats.internal += u32::from(d != 0)
        }
        while let Some((b, t, l)) = stack.pop() {
            if x >= b {
                stats.miss += 1;
                continue;
            }
            end = b;
            delta = t;
            text.truncate(l);
            stats.resume += 1;
            stats.saved += l as u32;
            break;
        }
        if x < n {
            assert!(end > x)
        }
    }
    assert_eq!(adj, 1);
    assert_eq!(stats.push, stats.miss + stats.resume);
    assert_eq!(stats.resume + 1, stats.leaves);
    assert_eq!(stats.steps + stats.saved, stats.tape);
    assert_eq!(stats.mass, n);
    if SHARP {
        assert_eq!(stats.miss, 0)
    }
    stats
}
pub fn header() {
    println!("id,psi,t,n,r,m,k,gaps,exitgaps,steps,leaves,positive,eq,live,push,miss,resume,shared,tape,flat,top,sharp,deep,area,seed,cross,nonempty")
}
pub fn stats(r: &[Run], id: usize, open: bool, p: usize) {
    if !open {
        return;
    }
    let mut rt = r.to_vec();
    rt.sort_unstable_by_key(|z| z.t);
    let n: usize = r.iter().map(|z| z.w).sum();
    let mut owner = vec![0u32; n];
    let mut pred = vec![0u32; n];
    for psi in [true, false] {
        let (src, image) = if psi { (&rt[..], r) } else { (r, &rt[..]) };
        for t in [2, 4, 8, 16, 32, 64] {
            let mut a = Vec::<Act>::new();
            let mut m = 0;
            let mut k = 0;
            for z in src {
                let (s, b) = if psi { (z.t, z.s) } else { (z.s, z.t) };
                let end = (s + z.w) as u32;
                if z.w >= t {
                    a.push(Act {
                        end,
                        delta: (b as u32).wrapping_sub(s as u32),
                        letter: Some(z.c),
                    });
                    k += 1;
                } else {
                    if let Some(h) = a.last_mut().filter(|h| h.letter.is_none()) {
                        h.end = end
                    } else {
                        a.push(Act {
                            end,
                            delta: (m as u32).wrapping_sub(s as u32),
                            letter: None,
                        })
                    }
                    m += z.w;
                }
                owner[s..s + z.w].fill(a.len() as u32 - 1)
            }
            let mut g = Vec::<(u32, u32)>::new();
            let mut last = 0;
            for z in image {
                let s = if psi { z.s } else { z.t };
                if z.w >= t {
                    pred[s..s + z.w].fill(last);
                } else {
                    last = (s + z.w - 1) as u32;
                    if let Some(x) = g.last_mut().filter(|x| x.1 == s as u32) {
                        x.1 = last + 1
                    } else {
                        g.push((s as u32, last + 1))
                    }
                    for i in s..s + z.w {
                        pred[i] = i as u32
                    }
                }
            }
            let l = census::<false>(&g, &owner, &a, &pred, p as u32);
            let h = census::<true>(&g, &owner, &a, &pred, p as u32);
            assert_eq!(
                Count {
                    push: h.push,
                    miss: 0,
                    top: h.top,
                    ..l
                },
                h
            );
            let row = [
                id as u32,
                psi as u32,
                t as u32,
                n as u32,
                r.len() as u32,
                m as u32,
                k as u32,
                g.len() as u32,
                (a.len() - k) as u32,
                l.steps,
                l.leaves,
                l.positive,
                l.eq,
                l.live,
                l.push,
                l.miss,
                l.resume,
                l.saved,
                l.tape,
                l.flat,
                l.top,
                h.top,
                l.deep,
                l.area,
                l.seed,
                l.crossing,
                l.internal,
            ];
            println!("{}", row.map(|z| z.to_string()).join(","))
        }
    }
}
