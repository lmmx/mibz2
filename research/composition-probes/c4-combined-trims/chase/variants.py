"""Put five twelve-lane chases in one build and time each on every block's own links.

`variants.py REPO TREE`: TREE is a checkout of 287d767fb (the combined source) to rewrite.
The build prints `CH old same new split keep`, each the fewest cycles of six runs of a block.
"""

import subprocess
import sys

R, TREE = sys.argv[1:3]
sh = lambda r: subprocess.check_output(
    ["git", "show", f"{r}:src/open/out_tail_tour.rs"], cwd=R, text=True
)


def fn(s):
    i = s.index("    unsafe fn run_out_u16_const_bits<")
    j = s.index("\n    }\n", i) + 7
    return s[i:j]


old = fn(sh("93c87c84e"))
cur = sh("287d767fb")
new = fn(cur)
pre = "    #[inline(never)]\n    #[allow(clippy::too_many_arguments)]\n"
ren = lambda f, n: pre + f.replace("run_out_u16_const_bits", n)
# split: first loop kept, drain in its own function
a = new.index("        // Every chain has started")
b = new.index("        if taken != m {", a)
drain = new[a:b]
call = """        let (taken, num_pages) = self.DR::<BITS, L, T>(
            links, root, stop, max_pages, out, seg_head, seg_tail, seg_tail_len,
            &mut follower, &mut owner, &mut state, &mut batch, taken, num_pages,
        )?;
"""


def dr(name, body):
    return (
        pre
        + f"""    fn {name}<const BITS: u32, const L: usize, T: Tape>(
        &mut self, links: &[u32], root: u32, stop: u32, max_pages: usize, out: &mut T,
        seg_head: &mut [u16; N], seg_tail: &mut [u16; N], seg_tail_len: &mut [u16; N],
        follower: &mut [usize; N], owner: &mut [usize; L], state: &mut [u32; L],
        batch: &mut [[u16; QUANTUM]; L], mut taken: usize, mut num_pages: usize,
    ) -> Option<(usize, usize)> {{
        let mask: u32 = (1u32 << BITS) - 1;
        let m = links.len();
        let mut complete = 0;
"""
        + body
        + """        let _ = complete;
        Some((taken, num_pages))
    }
"""
    )


split = new[:a] + call.replace("DR", "drain_s") + new[b:]
# keep: the 0.5.43 loop body untouched (finished-lane test kept), only its exit and the drain differ
k = old.index("        if taken != m {")
keep = old.replace("while complete < N {", "while next < N {")
k = keep.index("        if taken != m {")
keep = keep[:k] + call.replace("DR", "drain_s") + keep[k:]
names = ["v_old", "v_same", "v_new", "v_split", "v_keep"]
fns = "\n".join(
    [
        ren(old, "v_old"),
        ren(old, "v_same"),
        ren(new, "v_new"),
        ren(split, "v_split"),
        ren(keep, "v_keep"),
        dr("drain_s", drain),
    ]
)
s = cur
i = s.index("    unsafe fn run_out_u16_const_bits<")
i = s.rindex("\n    /// Rank 7b", 0, i) + 1
s = s[:i] + fns + "\n" + s[i:]
arms = ",\n".join(
    f"""{n} => {{ let r = self.{v}::<B,12,T>(links,&initial,root,stop,max_pages,out,&mut seg_head,&mut seg_tail,&mut seg_tail_len); ok = r.is_some(); }}"""
    for n, v in enumerate(names)
)
hook = """        macro_rules! bench { ($b:literal) => {{
            let mut best=[u64::MAX;5]; static C: std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
            let c=C.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
            for rep in 0..6 { for k in 0..5 { let v=(k+c+rep)%5; let v=if rep%2==1 {4-v} else {v};
                self.next_page.clear(); seg_head=[NONE_PAGE;N]; seg_tail=[NONE_PAGE;N]; seg_tail_len=[0;N];
                let ok; let t=core::arch::x86_64::_rdtsc();
                match v { ARMS , _=>unreachable!() }
                let t=core::arch::x86_64::_rdtsc()-t; if ok && t<best[v] {best[v]=t;} } }
            eprintln!("CH {} {} {} {} {}",best[0],best[1],best[2],best[3],best[4]);
            self.next_page.clear(); seg_head=[NONE_PAGE;N]; seg_tail=[NONE_PAGE;N]; seg_tail_len=[0;N];
        }}}
        unsafe { match bits { 17=>bench!(17), 18=>bench!(18), _=>{} } }
""".replace("ARMS", arms.replace("::<B,", "::<$b,"))
t = "        // SAFETY: `Kernel::finish` wired all `m` entries"
p = s.index(t, 0)
assert s.count(t) == 1
s = s[:p] + hook + s[p:]
open(TREE + "/src/open/out_tail_tour.rs", "w").write(s)
