"""Retain the two-stack geometry while lifting length to (raw, delivered)."""
import pathlib
import sys

p = pathlib.Path(sys.argv[1])
s = (p / "stacks.hpp").read_text()
def replace(a,b):
    global s
    assert s.count(a)==1,(a,s.count(a))
    s=s.replace(a,b)
replace('#include "data.hpp"', '#include <bits/stdc++.h>\nusing namespace std;\nusing Byte=uint8_t;')
replace('namespace stacks {', '''namespace stacks {
using Mass=long long;
constexpr Mass unit=1LL<<32;
inline int output_length(Mass v){return int(uint32_t(v));}
inline int input_length(Mass v){return int(v>>32);}''')
replace('int start = -1, count = 0, len = 0;', 'int start = -1, count = 0; Mass len = 0;')
replace('int length(int j) const { return j <= 256 ? int(j > 0)', 'Mass length(int j) const { return j <= 256 ? (j > 0 ? unit+1:0)')
# The original expanded-word reader is not used by this experiment.
s=s[:s.index('    void spell(')] + s[s.index('};\nstruct Stats'):]
replace('int depth = 0, sum = 0;', 'int depth = 0; Mass sum = 0;')
replace('int born, x, w, steps, len, bybirth', 'int born, x, w, steps; Mass len; int bybirth')
replace('int weight(int j)', 'Mass weight(int j)')
replace('int cost = 0)', 'Mass cost = 0)')
replace('int len = a[from]', 'Mass len = a[from]')
replace('int depth, int sum)', 'int depth, Mass sum)')
replace('int sum = weight(', 'Mass sum = weight(')
replace('int len = book.length(', 'Mass len = book.length(')
replace('s.volume += book.length(label);','s.volume += output_length(book.length(label));')
(p/'pair.hpp').write_text(s)
