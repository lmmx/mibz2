"""One producer change. Keep both the event representation and scatter identical."""


def change(variant, body, order, consume):
    if variant == "latest":
        return body, order, latest(consume)
    if variant not in ("select", "masked"):
        raise ValueError(variant)
    a = body.index("            let event = if total <= 16 {")
    b = body.index("            dest[used].write(event);", a)
    body = (
        body[:a]
        + """
            if total > 900_000 { return None; }
            let w = total as u32;
            let here = cnt[a];
            let increment = if w <= 16 { w << 12 } else { 0 };
            cnt[a] = here.wrapping_add(increment);
            // Subtract one width unit only for thin, then add the
            // complete width once. The thin and strip stores coincide.
            let tag = if w <= 16 {
                here.wrapping_sub(256)
            } else {
                0xf0000000 | a as u32
            };
            let event = tag.wrapping_add(w << 8);
"""
        + body[b:]
    )
    if variant != "select":
        a = body.index("            let increment = if w")
        b = body.index("            dest[used].write(event);", a)
        body = (
            body[:a]
            + """
            // Keep the byte in both cases. The sign of 16-w selects a
            // strip, including its one-unit correction to the width.
            let strip = ((16 - w as i32) >> 31) as u32;
            cnt[a] = here.wrapping_add((w << 12) & !strip);
            let common = here & (!strip | 255);
            let tag = common | (0xf0000100 & strip);
            let event = tag.wrapping_add((w-1) << 8);
"""
            + body[b:]
        )
    return body, order, consume


def latest(consume):
    """Store only the last event. Reconstruct the end when a strip or cut needs it."""
    consume = consume.replace(
        "let mut ends = starts;", "let mut ends = [u32::MAX; 256];"
    )
    a = consume.index("            // This store")
    b = consume.index("            if !LOCAL", a)
    consume = (
        consume[:a]
        + """            ends[a] = r;
"""
        + consume[b:]
    )
    consume = consume.replace(
        "std::array::from_fn(|a| (ends[a] - starts[a]) / 2)",
        "snapshot(&ends, &base, &starts)",
    )
    consume = consume.replace(
        "std::array::from_fn(|i| (ends[i] - starts[i]) / 2)",
        "snapshot(ends, base, starts)",
    )
    consume = consume.replace(
        "let at = (ends[a] - starts[a]) / 2;",
        "let at = count_to(ends[a]) + (base[a]-starts[a])/2;",
    )
    consume = consume.replace(
        "let cur = ends[a] as usize;", "let cur = (starts[a] + 2*at) as usize;"
    )
    consume = consume.replace("                ends[a] += 2;\n", "")
    consume = consume.replace("if m & 65535 == 0 {", "if !LOCAL && m & 65535 == 0 {")
    return (
        consume
        + """
#[inline(always)]
fn count_to(last: u32) -> u32 {
    if last == u32::MAX { 0 } else { (last >> 12) + ((last >> 8) & 15) + 1 }
}
#[inline(never)]
fn snapshot(last: &[u32; 256], base: &[u32; 256], starts: &[u32; 256]) -> [u32; 256] {
    std::array::from_fn(|i| count_to(last[i]) + (base[i] - starts[i])/2)
}
"""
    )
