"""Two isolated, uniquely addressed stores around the call in direct.rs."""
prefix="""
#[repr(align(64))]
struct Signal(std::sync::atomic::AtomicUsize);
static PRE: Signal=Signal(std::sync::atomic::AtomicUsize::new(0));
static POST: Signal=Signal(std::sync::atomic::AtomicUsize::new(0));
"""
driver=(d/'direct.rs').read_text()
driver=driver.replace('let t = std::time::Instant::now();','''
        assert_eq!(round,0);
        println!("begin {:p} {:p} {:p} {}",&PRE.0,&POST.0,input.as_ptr(),input.len());
        std::io::Write::flush(&mut std::io::stdout()).unwrap();
        let t = std::time::Instant::now();
        PRE.0.store(1,std::sync::atomic::Ordering::SeqCst);
''').replace('let ns = t.elapsed()', '''
        POST.0.store(1,std::sync::atomic::Ordering::SeqCst);
        let ns = t.elapsed()''').replace('let hash = buf.iter()', '''
                println!("range {:p} {}",buf.as_ptr(),buf.len());
                let hash = buf.iter()''')
append(lib,prefix+driver)
