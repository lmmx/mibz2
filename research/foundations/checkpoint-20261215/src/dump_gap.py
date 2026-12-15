"""Trace real strip geometry only at stock narrow entry."""

from pathlib import Path
import sys

p = Path(sys.argv[1]) / "src/open/endpoint/out_scratch_flat.rs"
s = p.read_text()
k = "self.induced_out_scratch_flat_with::<Narrow>(ns, n, thin, stats, most, scratch_out)"
assert s.count(k) == 1
p.write_text(
    s.replace(
        k,
        """
    use std::io::Write;
    let mut f=std::fs::OpenOptions::new().create(true).append(true).open(std::env::var("STRIP_OUT").unwrap()).unwrap();
    let mut data=Vec::<u8>::new();
    for &z in [ns as u32,n,stats.retained as u32,scratch_out.len() as u32].iter().chain(thin.iter()).chain(self.edges[..4*ns].iter()){
        data.extend_from_slice(&z.to_le_bytes());
    }
    f.write_all(&data).unwrap();
    """
        + k,
    )
)
