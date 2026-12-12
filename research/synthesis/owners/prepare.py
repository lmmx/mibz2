from pathlib import Path
import sys
d=Path(sys.argv[1])
s=Path('../stops/stops.hpp').read_text()
s=s.replace('V<u> prev,served,order;','V<u> prev,served,order,post;')
s=s.replace('path.pop_back();continue;', 'post.push_back(f.at);path.pop_back();continue;')
assert s.count('post.push_back')==1
(d/'stops.hpp').write_text(s)
