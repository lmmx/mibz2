"""The safety reviewer's corrections to a dictionary tree: review_fixes.py TREE"""
import re,sys
T=sys.argv[1]; p=T+'/src/open/out_tail_tour.rs'; s=open(p).read()
def one(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
one('''        // `dict` are disjoint borrows, and `Program::capture` verified every code.
''','''        // `dict` are disjoint borrows. The codes are below the word count, though nothing checks them
        // here: every link of a block is wired with a word's code or rewritten by `edited_length` with
        // one, no word goes after that, and a capture records its tape from those links and takes the
        // dictionary with them. The caller passes back that capture's own unmodified pages, and a
        // program that is reset or refused has none (`len` is 0).
''')
one('''    while p_cur < p_end {
        let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
        debug_assert!(w + 1 < dict.offs.len());
''','''    // Here `dst` is at most `INLINE` bytes below `limit` for each code left. A short word writes
    // `INLINE` and goes on by no more, for one code less. A long one is copied only if this holds after it.
    while p_cur < p_end {
        let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
        debug_assert!(w + 1 < dict.offs.len());
''')
s=s.replace("Here `dst` is at most `INLINE` bytes below `limit` for each code left.","Here `limit` is at least `INLINE` bytes past `dst` for each code left.")
open(p,'w').write(s)
p=T+'/src/open/out_tail_tour/program.rs'; s=open(p).read(); n=0
def add(m):
    global n; n+=1
    return m[1]+'        // (from here on a refusal leaves no program, whatever the caller does)\n        self.len = 0;\n'
if re.search(r'\n    fn tape(<[^>]*>)?\(',s):
    s=re.sub(r'(\n    fn tape(?:<[^>]*>)?\(\n.*?\) -> Option<usize> \{\n)',add,s,count=1,flags=re.S)
else:
    s=re.sub(r'(\n    pub\(in crate::open\) fn capture(?:<[^>]*>)?\(\n.*?\) -> Option<usize> \{\n)',add,s,count=1,flags=re.S)
assert n==1; open(p,'w').write(s)
