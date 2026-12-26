import sys
W=sys.argv[1]+'/src/'
def ed(f,*r):
    s=open(W+f).read()
    for x,y in r:
        assert s.count(x)==1,(f,s.count(x),x); s=s.replace(x,y)
    open(W+f,'w').write(s)
exec(open('/tmp/claude-0/s/453378708451/scratchpad/proto/instrfp.py').read().split("ed('open/out_tail_tour/program.rs',")[0].split("def ed")[0].replace("W=","W_=")) if 0 else None
where='''impl Program {
    pub(crate) fn where_(&self) -> Vec<usize> {
        vec![self.slots.as_ptr() as usize, self.slots.capacity() * INLINE, self.widths.as_ptr() as usize, self.widths.capacity(), self.long.as_ptr() as usize, self.long.capacity() * 8, self.arena.next_page.as_ptr() as usize, self.arena.next_page.capacity() * 2, self.segments.as_ptr() as usize, self.segments.capacity() * 6, self.len]
    }
'''
ed('open/out_tail_tour/program.rs',('impl Program {\n',where))
s=open(W+'open.rs').read(); i=s.index("    pub(crate) fn try_program_ranks"); k=s.rfind("\n\n",0,i)+2
s=s[:k]+"    pub(crate) fn where_(&self) -> Vec<usize> { vec![self.open.edges.as_ptr() as usize, self.open.edges.capacity() * 4] }\n\n"+s[k:]
x="        let (stats, root, bits) = built?;\n"; i=s.index("fn try_program_ranks"); j=s.index(x,i); s=s[:j]+x+"        crate::placed::contiguous::mark(2);\n"+s[j+len(x):]
open(W+'open.rs','w').write(s)
s=open(W+'placed/contiguous.rs').read()
def sub(x,y):
    global s
    assert s.count(x)==1,(s.count(x),x); s=s.replace(x,y)
sub("struct Decode<'a> {",'''#[repr(align(64))]
pub struct Line(pub [std::sync::atomic::AtomicU64; 8]);
#[allow(clippy::declare_interior_mutable_const)]
const L0: Line = Line([const { std::sync::atomic::AtomicU64::new(0) }; 8]);
pub static MARKS: [Line; 32] = [L0; 32];
pub static JOBS: Mutex<Vec<Vec<usize>>> = Mutex::new(Vec::new());
#[inline(never)]
pub fn mark(i: usize) { MARKS[i].0[0].fetch_add(1, std::sync::atomic::Ordering::SeqCst); }

struct Decode<'a> {''')
sub("                    let (plan, buf) = decoder.plan(data, bits[i], levels[i], recycled, k)?;\n",'''                    let ll0 = decoder.scratch.ll.as_ptr() as usize;
                    mark(0);
                    let (plan, buf) = decoder.plan(data, bits[i], levels[i], recycled, k)?;
                    let pre0 = buf.pre.as_ptr() as usize;
                    mark(1);
                    let mut v = vec![i, plan.len, pre0, ll0, buf.pre.as_ptr() as usize, buf.pre.capacity(), decoder.scratch.ll.as_ptr() as usize, decoder.scratch.ll.capacity()];
                    match buf.program.as_ref() { Some(p) => v.extend(p.where_()), None => v.extend([0; 11]) }
                    v.extend(decoder.scratch.inverse.where_());
                    v.extend([decoder.scratch.rle.as_ptr() as usize, decoder.scratch.rle.capacity(), data.as_ptr() as usize, (bits[i] / 8) as usize, decoder.ranks.strips.as_ptr() as usize, decoder.ranks.strips.capacity() * 4, decoder.syms.bytes.as_ptr() as usize, decoder.syms.bytes.capacity()]);
                    JOBS.lock().unwrap().push(v);
''')
sub("                    if buf.finish(dst, k)? != stored {\n                        return None;\n                    }\n","                    if buf.finish(dst, k)? != stored {\n                        return None;\n                    }\n                    mark(3);\n")
open(W+'placed/contiguous.rs','w').write(s)
