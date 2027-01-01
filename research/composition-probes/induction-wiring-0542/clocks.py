"""Only in diagnostic scratch trees. Sum wall ns across workers for four disjoint scopes."""
from pathlib import Path

def insert(p, after, target, code):
    s=p.read_text()
    i=s.index(target,s.index(after))
    p.write_text(s[:i]+code+'\n'+s[i:])

p=Path('src/open/endpoint/out_scratch_flat.rs')
f='fn induced_out_scratch_flat_with<'
insert(p,f,'let tape = FlatSlice::create', 'let iw0 = std::time::Instant::now();')
insert(p,f,'let (mut remaining, mut steps) = (n - removed_mass', 'let iw1 = std::time::Instant::now();')
insert(p,f,'let live_nodes_words =', 'let iw2 = std::time::Instant::now();')
insert(p,f,'Some(cursors)', '''
    let iw3 = std::time::Instant::now();
    crate::iw_add(0, iw1.duration_since(iw0));
    crate::iw_add(1, iw2.duration_since(iw1));
    crate::iw_add(2, iw3.duration_since(iw2));
''')
p=Path('src/open.rs')
f='fn wire_fwd_edges<const'
# Wrapper includes fallback and every early return.
s=p.read_text()
i=s.index('let collect_aa',s.index(f))
j=s.index('\n}\n',i)
p.write_text(s[:i]+'''let start_iw = std::time::Instant::now();
    (|| {
    '''+s[i:j]+'''
    })();
    crate::iw_add(3, start_iw.elapsed());'''+s[j:])
p=Path('src/lib.rs')
with p.open('a') as f:
    f.write('''
static IW: [std::sync::atomic::AtomicU64; 8] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 8];
fn iw_add(i: usize, t: std::time::Duration) {
    use std::sync::atomic::Ordering::Relaxed;
    IW[i].fetch_add(t.as_nanos() as u64, Relaxed);
    IW[i+4].fetch_add(1, Relaxed);
}
pub fn iw_get() -> [u64; 8] {
    std::array::from_fn(|i| IW[i].swap(0, std::sync::atomic::Ordering::Relaxed))
}
''')
p=Path('research/cost-map/recalibration/driver.rs')
insert(p, 'for call in 0..calls {', 'println!(', 'eprintln!("{:?}", mibz2::iw_get());')
