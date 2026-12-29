"""Add the switchable cap and count to that worktree."""

from pathlib import Path
p=Path('wt/src/open.rs');t=p.read_text()
def rep(o,n):
    global t; assert t.count(o)==1,(o,t.count(o)); t=t.replace(o,n)
i=t.index('fn dense(n'); j=t.index('        Cap {',i); k=t.index('\n    }\n',j)
print(t[i:k])
t=t[:j]+'''if RAISE.load(std::sync::atomic::Ordering::Relaxed) > 0 {
            let r = u64::from(RAISE.load(std::sync::atomic::Ordering::Relaxed));
            return Cap { m: (n as u64 * r / 100) as u32, strips: DENSE_STRIPS };
        }
        '''+t[j:]
rep('fn within_cap(records: &[u16], p: u32, limit: u32, cap: Cap) -> bool {\n','''pub(crate) static RAISE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub(crate) static FAST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Counts retained rows and thick strips of injective records with one lane-wise pass.
#[inline(always)]
fn count_body(records: &[u16], limit: u16, cap: Cap) -> Option<(u32, u32)> {
    const LANE: usize = 128;
    let first = *records.first()?;
    let w0 = first & 0xFF;
    let limit = 16u16.max(limit.min(16));
    let (mut m, mut ns) = if w0 <= limit { (u32::from(w0), 0) } else { (0, 1u32) };
    let (prev, next) = (&records[..records.len() - 1], &records[1..]);
    let (mut a, mut b) = (prev.chunks_exact(LANE), next.chunks_exact(LANE));
    let mut step = |a: &[u16], b: &[u16]| -> bool {
        let (mut t, mut k, mut e) = (0u16, 0u16, 0u16);
        for (&x, &y) in a.iter().zip(b) {
            let w = y & 0xFF;
            let thin = w <= limit;
            let s = if (x ^ y) < 0x100 { 0xFFFFu16 } else { 0 };
            t = t.wrapping_add(if thin { w } else { 0 });
            k = k.wrapping_add(u16::from(!thin));
            e |= s & ((x & 0xFF) ^ 127);
            t = t.wrapping_sub(s & (if thin { w } else { 0 }));
            k = k.wrapping_sub(s & u16::from(!thin));
        }
        m += u32::from(t);
        ns += u32::from(k);
        e == 0
    };
    for (x, y) in a.by_ref().zip(b.by_ref()) {
        if !step(x, y) {
            return None;
        }
    }
    let _ = cap;
    if !step(a.remainder(), b.remainder()) {
        return None;
    }
    Some((m, ns))
}
#[inline(never)]
fn count_avx2(records: &[u16], limit: u16, cap: Cap) -> Option<(u32, u32)> {
    count_body(records, limit, cap)
}

fn within_cap(records: &[u16], p: u32, limit: u32, cap: Cap) -> bool {
    if FAST.load(std::sync::atomic::Ordering::Relaxed) {
        if let Some((m, ns)) = count_avx2(records, 16, cap) {
            // the marked row may add one retained row and one strip, or remove one strip
            if m < cap.m && (ns as usize) < cap.strips {
                return true;
            }
            if m > cap.m || ns as usize > cap.strips.saturating_add(1) {
                return false;
            }
        }
    }
    within_cap_scalar(records, p, limit, cap)
}
fn within_cap_scalar(records: &[u16], p: u32, limit: u32, cap: Cap) -> bool {
''')
p.write_text(t)
l=Path('wt/src/laps.rs'); s=l.read_text()
l.write_text(s+'''pub fn config(raise: u32, fast: bool) {
    crate::open::RAISE.store(raise, std::sync::atomic::Ordering::Relaxed);
    crate::open::FAST.store(fast, std::sync::atomic::Ordering::Relaxed);
}
''')
e=Path('wt/examples/laps.rs'); s=e.read_text()
s=s.replace('let mut best','if a.len()>5{mibz2::laps::config(a[4].parse().unwrap(),a[5]=="1");}\nlet mut best',1).replace('let mut out=vec![1u8;cap];','let mut out=vec![1u8;cap];let mut want=0u64;')
s=s.replace('if r==0{continue}','let mut h=0xcbf29ce484222325u64;if r==0{for c in out[..n].chunks_exact(8){h=(h^u64::from_le_bytes(c.try_into().unwrap())).wrapping_mul(0x100000001b3);}want=h;eprintln!("hash {want:016x}");continue}')
e.write_text(s)
