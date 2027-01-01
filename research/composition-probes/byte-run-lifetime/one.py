"""Complete the parallel-only ratio matrix. As before 0 denotes plain decode."""
from pathlib import Path
s=Path(__file__).with_name('screen.py').read_text()
assert s.count('for w in [0,2,3,4]:')==1
s=s.replace('for w in [0,2,3,4]:','for w in [1]:')
exec(compile(s,'screen.py','exec'))
