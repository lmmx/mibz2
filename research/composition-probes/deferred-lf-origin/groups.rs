// A span stays in one group and one source tile. The first patch is
// already excluded, so the only possible early stop is a repeat digit.
#[target_feature(enable = "avx2,bmi2")]
#[inline(never)]
unsafe fn group(
    q: &mut Queue,
    data: &mut Storage,
    table: &mut Table<'_>,
    ranks: &[u8],
    out: &mut [u16],
) -> usize {
    let idx = q.next;
    let page = idx >> 6;
    let mut e = q.ends;
    let mut head = q.head;
    let mut i = 0;
    for (&s, dst) in ranks.iter().zip(out) {
        if s <= 1 {
            break;
        }
        let rank = s.wrapping_add(127);
        let before = e;
        let change = _mm256_cmpgt_epi8(_mm256_set1_epi8(rank as i8), before);
        e = _mm256_sub_epi8(before, change);
        let j = _mm256_movemask_epi8(change).trailing_ones() as usize;
        let suffix = ends(before)[j & 31].wrapping_sub(rank) & 63;
        let p = page.wrapping_sub(j) & 31;
        let live = data.live[p];
        let one = _pdep_u64(1u64 << suffix, live);
        debug_assert_ne!(one, 0);
        let source = (p << 6) | (one.trailing_zeros() as usize & 63);
        debug_assert!(source < idx + i);
        data.live[p] = live ^ one;
        let code = data.values[source];
        data.values[(idx + i) & 2047] = head;
        *dst = code;
        head = if code & 127 == 127 {
            table.spill(code)
        } else {
            code + 1
        };
        i += 1;
    }
    q.ends = e;
    q.next = idx + i;
    q.head = head;
    if q.next & 63 == 0 && i > 0 {
        if q.next == 2048 {
            Queue::pack(&mut data.values, &data.live);
            data.live = [!0; 32];
            data.live[0] = !1;
            q.ends = Queue::reset();
            q.next = 256;
        } else {
            let mut p = ends(e);
            p.copy_within(..31, 1);
            p[0] = 128;
            q.ends = vector(p);
        }
    }
    i
}
