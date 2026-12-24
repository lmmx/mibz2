// Diagnostics only. Scan the interval overlay in rank order. A component
// ends exactly at a simultaneous cut. Never follow a text position.
use super::Run;
pub fn census(r: &[Run]) -> String {
    let mut order: Vec<_> = (0..r.len()).collect();
    order.sort_unstable_by_key(|&i| r[i].t);
    let mut next = vec![None; r.len()];
    let mut head = vec![true; r.len()];
    let mut j = 0;
    let mut groups = 0;
    let mut area = 0;
    let mut exact = 0;
    let mut pair = 0;
    let mut unit = 0;
    let mut width2 = 0;
    let mut thick = 0;
    let mut solo = 0;
    let mut long = 0;
    let mut longest = 0;
    let mut lanes = 0;
    let mut sum = 0;
    let mut r_unit = 0;
    let mut r_wide = 0;
    let mut area_long = 0;
    let mut leftover = 0;
    let mut pure = 0;
    let mut base = 0;
    let mut a = 0;
    let mut b = 0;
    for i in order {
        let x = r[i];
        a += 1;
        if x.t == r[j].s && x.w == r[j].w {
            next[i] = Some(j);
            head[j] = false;
            exact += 1
        }
        loop {
            let y = r[j];
            let end = y.s + y.w;
            pair += 1;
            if end <= x.t + x.w {
                j += 1;
                b += 1
            }
            if end == x.t + x.w {
                if a + b > 2 {
                    groups += 1;
                    area += end - base;
                    if a == 1 || b == 1 {
                        pure += 1
                    }
                }
                a = 0;
                b = 0;
                base = end
            }
            if end >= x.t + x.w {
                break;
            }
        }
    }
    for (i, &h) in head.iter().enumerate() {
        if !h {
            continue;
        }
        let mut len = 1;
        let mut v = i;
        while let Some(z) = next[v] {
            len += 1;
            v = z
        }
        let w = r[i].w;
        lanes += w;
        if w == 1 {
            unit += 1;
            r_unit += len
        }
        if w == 2 {
            width2 += 1
        }
        if w > 16 {
            thick += 1;
            r_wide += len
        }
        if len == 1 {
            solo += 1
        }
        if len > 16 {
            long += 1;
            area_long += len * w
        }
        longest = longest.max(len);
        sum += len;
        leftover += len * w;
    }
    assert_eq!(lanes, area);
    let q = r.len() - exact;
    format!("{q},{groups},{pure},{area},{},{unit},{width2},{thick},{solo},{long},{longest},{r_unit},{r_wide},{area_long},{},{}",pair-exact,r.len()-sum,leftover)
}
