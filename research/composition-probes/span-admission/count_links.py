"""Apply in the disposable probe tree only, before cargo build."""
from pathlib import Path

bwt = Path("src/bwt.rs")
s = bwt.read_text()
i = s.index("impl InverseBwt for Segmented {")
j = s.index("/// The cooperative inverse BWT", i)
part = s[i:j]
for name in ("walk_back_room", "walk_segments_room", "walk_back_room_with_kernels"):
    call = f"{name}(&mut self.tt,"
    assert part.count(call) == (1 if name.endswith("kernels") else 2)
    part = part.replace(call, "crate::stream_composed::count_links(self.tt.0.len()); " + call)
bwt.write_text(s[:i] + part + s[j:])
