import sys
p=sys.argv[1]+'/src/parallel.rs'; s=open(p).read()
s=s.replace('''            Ok(CompactEvent::Done) => return finish(None),
''','''            Ok(CompactEvent::Done) => {
                let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
                unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
                SCAN_NS.store(t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64, Ordering::SeqCst);
                return finish(None);
            }
''')
s=s.replace('''fn worker<I: super''','''pub static SCAN_NS: AtomicU64 = AtomicU64::new(0);
pub static NOWORK: AtomicBool = AtomicBool::new(false);
fn worker<I: super''',1)
s=s.replace('''        mark!(DecodeStart, place);
''','''        if NOWORK.load(Ordering::Relaxed) {
            let mut st = shared.lock();
            if st.free_syms.len() < slots { st.free_syms.push(std::mem::take(&mut symbols.syms)); }
            let wake = shared.insert_locked(&mut st, place, Ok(vec![0u8; 1]));
            drop(st);
            if wake { shared.cv.notify_one(); }
            continue;
        }
        mark!(DecodeStart, place);
''',1)
open(p,'w').write(s)
p=sys.argv[1]+'/Cargo.toml'; s=open(p).read()
if '\nlibc' not in s: s=s.replace('\n[dependencies]\n','\n[dependencies]\nlibc = "0.2"\n')
open(p,'w').write(s)
