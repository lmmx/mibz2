"""Extract only the function under test verbatim, no cargo dependencies."""
import subprocess as sp, sys
from pathlib import Path
here=Path(__file__).resolve().parent
d=Path(sys.argv[1]).resolve()
d.mkdir(parents=True)
s=(here/"repair.rs").read_text()
(d/"settle.rs").write_text(s[s.index("fn settle("):s.index("pub(super) fn finish(")])
(d/"moves.rs").write_bytes((here/"moves.rs").read_bytes())
sp.run(["rustc","--edition=2021","-Copt-level=2","-Cdebug-assertions","-Coverflow-checks","moves.rs"],cwd=d,check=True)
sp.run([d/"moves"],check=True)
