"""Add room-certificate miss counts to an already audited snapshot only."""

from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
for arm in sys.argv[1:]:
    p = ROOT / "target/open-strict-phase-loop" / arm / "src/open/endpoint.rs"
    s = p.read_text()
    s = s.replace("AtomicU64; 6]", "AtomicU64; 7]").replace(
        "AtomicU64::new(0)}; 6]", "AtomicU64::new(0)}; 7]"
    )
    pattern = r"\(self.a.len\(\) - self.top\) / RULE >= \((width|aw|bw) - 1\) as usize"

    def replace(match):
        """Preserve the gate result and count only evaluated room failures."""
        return (
            "{ let fits = "
            + match[0]
            + "; #[cfg(test)] if !fits { PHASE_COUNTS[6].fetch_add(1, std::sync::atomic::Ordering::Relaxed); } fits }"
        )

    s, n = re.subn(pattern, replace, s)
    assert n in (1, 2)
    p.write_text(s)
