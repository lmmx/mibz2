import sys
W=(sys.argv[1] if len(sys.argv)>1 else '/tmp/claude-0/s/453378708451/scratchpad/proto/srcfp')+'/src/'
def ed(f,*r):
    s=open(W+f).read()
    for x,y in r:
        assert s.count(x)==1,(f,s.count(x),x); s=s.replace(x,y)
    open(W+f,'w').write(s)
ed('open/out_tail_tour/program.rs',('impl Program {\n','''impl Program {
    pub(crate) fn where_(&self) -> Vec<usize> {
        vec![self.slots.as_ptr() as usize, self.slots.capacity() * INLINE, self.widths.as_ptr() as usize, self.widths.capacity(), self.long.as_ptr() as usize, self.long.capacity() * 8, self.arena.next_page.as_ptr() as usize, self.arena.next_page.capacity() * 2, self.segments.as_ptr() as usize, self.segments.capacity() * 6, self.len]
    }
'''))
ed('open.rs',("        // (a refused capture starts again","        crate::placed::contiguous::mark(2);\n        // (a refused capture starts again"),
 ("        shelf.spell(&mut lent.words);\n","        shelf.spell(&mut lent.words);\n        crate::placed::contiguous::WD.lock().unwrap().clone_from(&vec![lent.words.as_ptr() as usize, lent.words.len()]);\n"))
s=open(W+'placed/contiguous.rs').read()
def sub(x,y,c=1):
    global s
    assert s.count(x)==c,(s.count(x),x); s=s.replace(x,y)
sub("fn borrow<T>(shelf: &Mutex<Vec<Vec<T>>>, own: &mut Vec<T>) {\n","fn borrow<T>(shelf: &Mutex<Vec<Vec<T>>>, own: &mut Vec<T>, k: usize) {\n    mark(4 + k);\n")
sub("fn give<T>(shelf: &Mutex<Vec<Vec<T>>>, own: &mut Vec<T>) {\n    if own.capacity() != 0 {\n","fn give<T>(shelf: &Mutex<Vec<Vec<T>>>, own: &mut Vec<T>, k: usize) {\n    if own.capacity() != 0 {\n        mark(8 + k);\n")
import re
for n,k in (('symbols',0),('queues',1),('strips',2),('links',3),('words',8)):
    s=re.sub(r'((?:borrow|give)\(&(?:self|shelf)\.%s, [^;]*)\);'%n,r'\1, %d);'%k,s)
sub("        self.frames.keep(&mut lent.used, &mut lent.spare, n);\n        lent.last.1 = n;","        self.frames.keep(&mut lent.used, &mut lent.spare, n);\n        *QF.lock().unwrap() = lent.used.iter().map(|f| f.as_ptr() as usize).collect();\n        lent.last.1 = n;")
sub("        self.frames.keep(tape, &mut lent.spare, n);","        self.frames.keep(tape, &mut lent.spare, n);\n        *TF.lock().unwrap() = tape.iter().map(|f| f.as_ptr() as usize).collect();")
sub("        tape.clear();\n","        tape.clear();\n        mark(9);\n")
sub("        let (was, filled) = lent.last;\n","        mark(5);\n        let (was, filled) = lent.last;\n")
sub("struct Decode<'a, 'f> {",'''#[repr(align(64))]
pub struct Line(pub [std::sync::atomic::AtomicU64; 8]);
#[allow(clippy::declare_interior_mutable_const)]
const L0: Line = Line([const { std::sync::atomic::AtomicU64::new(0) }; 8]);
pub static MARKS: [Line; 32] = [L0; 32];
pub static JOBS: Mutex<Vec<Vec<usize>>> = Mutex::new(Vec::new());
pub static QF: Mutex<Vec<usize>> = Mutex::new(Vec::new());
pub static TF: Mutex<Vec<usize>> = Mutex::new(Vec::new());
pub static WD: Mutex<Vec<usize>> = Mutex::new(Vec::new());
#[inline(never)]
pub fn mark(i: usize) { MARKS[i].0[0].fetch_add(1, std::sync::atomic::Ordering::SeqCst); }

struct Decode<'a, 'f> {''')
i=s.index("                Work::Plan(i, mut buf) => {\n"); j=s.index("                    let mut st = self.state.lock().unwrap();",i)
s=s[:i]+'''                Work::Plan(i, mut buf) => {
                    let (pre0, ll0) = (buf.pre.as_ptr() as usize, decoder.scratch.ll.as_ptr() as usize);
                    for l in [&QF, &TF, &WD] { l.lock().unwrap().clear(); }
                    mark(0);
                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k, shelf)?;
                    mark(1);
                    let mut v = vec![i, plan.len, pre0, ll0, buf.pre.as_ptr() as usize, buf.pre.capacity(), decoder.scratch.ll.as_ptr() as usize, decoder.scratch.ll.capacity()];
                    match buf.program.as_ref() { Some(p) => v.extend(p.where_()), None => v.extend([0; 11]) }
                    { let g = shelf.links.lock().unwrap(); match g.last() { Some(x) => v.extend([x.as_ptr() as usize, x.capacity() * 4]), None => v.extend([0, 0]) } }
                    { let g = shelf.queues.lock().unwrap(); match g.last() { Some(x) => v.extend([x.as_ptr() as usize, x.capacity()]), None => v.extend([0, 0]) } }
                    let st = { let g = shelf.strips.lock().unwrap(); match g.last() { Some(x) => [x.as_ptr() as usize, x.capacity() * 4], None => [0, 0] } };
                    v.extend([ data.as_ptr() as usize, (bits[i] / 8) as usize, st[0], st[1]]);
                    { let g = shelf.symbols.lock().unwrap(); match g.last() { Some(x) => v.extend([x.as_ptr() as usize, x.capacity()]), None => v.extend([0, 0]) } }
                    { let w = WD.lock().unwrap(); if w.is_empty() { v.extend([0, 0]) } else { v.extend(w.iter()) } }
                    for l in [&QF, &TF] { let l = l.lock().unwrap(); v.push(l.len()); v.extend(l.iter()); }
                    JOBS.lock().unwrap().push(v);
'''+s[j:]
sub("                    if buf.finish(dst, k)? != stored {\n                        return None;\n                    }\n","                    if buf.finish(dst, k)? != stored {\n                        return None;\n                    }\n                    mark(3);\n")
open(W+'placed/contiguous.rs','w').write(s)
