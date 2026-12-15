"""Time the production whole reader, including the outstanding front and verification."""
from pathlib import Path
import sys
here=Path(__file__).parent
raw=(here/"tour_patch.py").read_text()
# Preserve the stock walk. Only add two timers around its original calls.
raw=raw[:raw.index("s=once(s,\"fn run_out_u16_v2(")]
exec(compile(raw,str(here/"tour_patch.py"),"exec"))
f.write_text(s)
f=root/"lib.rs"
s=f.read_text().replace("AtomicU64;16","AtomicU64;24").replace("AtomicU64::new(0)};16","AtomicU64::new(0)};24").replace("[u64;16]","[u64;24]")
i=s.index("pub(crate) fn decode_owned<")
j=s.index("/// Where ",i)
p=s[i:j]
p=before(p,"let runs_n: Option<usize> =",start())
p=before(p,"if let Some(n) = runs_n",tick(15))
p=p.replace("let mut out = take(n, std::mem::take",start()+"let mut out = take(n, std::mem::take",1)
p=before(p,"let done = s.inverse.invert_runs",next_tick(16))
p=before(p,"if !done {",tick(17))
p=before(p,"let computed = rle::unrle_in_place",start())
p=before(p,"let computed = computed?;",tick(18))
p=before(p,"let cooperative = s.inverse.wants_checkpoints();",start())
p=before(p,"    Ok(out)\n}",tick(19))
s=s[:i]+p+s[j:]
f.write_text(s)
f=root/"open.rs"
s=f.read_text()
i=s.index("    fn finish_with<")
j=s.index("        (stats, mark, bits)",i)
p=s[i:j]
p=before(p,"let First {",start())
p=before(p,"let mut cursors = if INDUCE {",tick(20))
p=before(p,"stats.bands = self.bands.len();",start())
f.write_text(s[:i]+p+tick(21)+s[j:])
f=root/"rle.rs"
s=f.read_text()
i=s.index("pub(crate) fn unrle_in_place(")
k=s.index("    find_runs(buf, runs, k)?;",i)
s=s[:k]+start()+"find_runs(buf, runs, k)?;"+tick(22)+s[k+len("    find_runs(buf, runs, k)?;"):]
f.write_text(s)

