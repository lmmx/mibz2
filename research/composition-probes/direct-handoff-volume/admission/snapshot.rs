//! Private test harness inside parallel::plan_tests. No host reads or clocks.
#![forbid(unsafe_code)]

use super::*;

fn capable() -> Kernels {
    Kernels {
        avx2: true,
        clmul: true,
        ..Kernels::scalar()
    }
}

// Frozen predicates from 935239c7. Deliberately do not use any new helper.
fn before(threads: usize, k: Kernels, fs: &dyn Fs, cache: &MachineCache) -> Option<usize> {
    if FORCED.with(|c| c.get()).is_some()
        || threads < from_cores(DIRECT_FROM_CORES).max(2)
        || !general_kernels(k)
    {
        return None;
    }
    let m = overridden().unwrap_or_else(|| Machine::read(fs, cache));
    if FORCED.with(|c| c.get()).is_some() || !general_kernels(k) || m.quota != Quota::Unlimited {
        return None;
    }
    let t = m.target.as_ref()?;
    (shared_cores(t) && threads >= t.phys && t.phys >= from_cores(DIRECT_FROM_CORES).max(2))
        .then(|| threads.min(t.phys))
}

fn recording(fs: &FakeFs) -> Recording<'_> {
    Recording {
        fs,
        read: Default::default(),
    }
}

fn counts(r: &Recording<'_>) -> (usize, usize) {
    let all = r.read.borrow();
    let dirs = all.iter().filter(|s| r.fs.dirs.contains(*s)).count();
    (all.len() - dirs, dirs)
}

#[test]
fn price() {
    let k = capable();
    let all = i9_pinned("0-19");
    for n in [1, 8, 10, 20] {
        let (a, b) = (MachineCache::new(), MachineCache::new());
        for state in ["cold", "hit"] {
            let r = recording(&all);
            let s = recording(&all);
            let old = before(n, k, &r, &a);
            let trial = direct_workers_read(n, k, &s, &b);
            let (x, xd) = counts(&r);
            let (y, yd) = counts(&s);
            println!(
                "reads {n} {state} {old:?} {trial:?} {x} {y} {xd} {yd} saved={}",
                x as isize - y as isize
            );
            assert_eq!(old, trial);
            assert_eq!(old, (n >= 10).then_some(10));
            assert_eq!(xd, yd);
            if n == 1 {
                assert_eq!((x, y, xd), (0, 0, 0));
            } else {
                assert_eq!(
                    (x, y, xd),
                    if state == "cold" {
                        (214, 90, 4)
                    } else {
                        (49, 8, 4)
                    }
                );
            }
            assert!(b.machine.get().is_none() && b.l3.get().is_none());
        }
        // Pay for a subsequent full snapshot, even after a refusal.
        let (a, b) = (MachineCache::new(), MachineCache::new());
        let r = recording(&all);
        let s = recording(&all);
        assert_eq!(before(n, k, &r, &a), direct_workers_read(n, k, &s, &b));
        assert_eq!(Machine::read(&r, &a), Machine::read(&s, &b));
        let (x, xd) = counts(&r);
        let (y, yd) = counts(&s);
        println!(
            "followed-by-full {n} {x} {y} {xd} {yd} saved={}",
            x as isize - y as isize
        );
        assert_eq!(x - y, if n == 1 { 0 } else { 41 });
        assert_eq!(xd, yd);
    }
}

#[test]
fn equivalence() {
    let (a, b, independent) = (
        MachineCache::new(),
        MachineCache::new(),
        MachineCache::new(),
    );
    let pd = std::io::ErrorKind::PermissionDenied;
    let quota = "/sys/fs/cgroup/user.slice/cpu.max";
    let sys = "/sys/devices/system/cpu";
    let shared = || i9_pinned("0-19");
    let base = shared();
    let mut files = vec![
        shared(),
        shared(),
        i9_pinned("0-9"),
        i9_pinned("0,10"),
        i9_pinned("0-7,10-17"),
        i9_pinned("0-5,10-15"),
        i9_pinned("0-19"),
        shared().file(quota, "800000 100000\n"),
        shared().file(quota, "50000 100000\n"),
        shared().fails(quota, pd),
        shared().file(quota, "2500000 100000\n"),
        shared().file(quota, "bad\n"),
        shared().file(quota, "max 100000\n"),
        shared().file("/sys/fs/cgroup/cgroup.type", "domain\n"),
        shared().without("/sys/fs/cgroup/user.slice/u"),
        shared().without("/proc/self/status"),
        shared().without("/proc/self/cgroup"),
        shared().without("/proc/self/mountinfo"),
        shared().file("/proc/self/cgroup", "0::/x\n0::/y\n"),
        i9_pinned(""),
        i9_pinned("bad"),
        shared().without(&format!("{sys}/online")),
        shared().without(&format!("{sys}/present")),
        shared().file(&format!("{sys}/online"), "0-9,12\n"),
        shared().file(&format!("{sys}/present"), "0-7,10-17\n"),
        shared().file(&format!("{sys}/cpu4/cache/index3/size"), "4096K\n"),
        shared().file(&format!("{sys}/cpu9/cache/index3/level"), "2\n"),
        shared().file(&format!("{sys}/cpu12/topology/core_id"), "bad\n"),
        shared().fails(&format!("{sys}/cpu13/topology/physical_package_id"), pd),
        i9_pinned("0-7,10-17").fails(&format!("{sys}/cpu19/topology/core_id"), pd),
        shared(),
    ];
    // Check every target file independently after a cold start.
    for path in base.files.keys().filter(|p| p.starts_with(sys)) {
        files.push(shared().fails(path, pd));
    }
    let mut decisions = 0;
    let mut eligible = 0;
    for (index, fs) in files.iter().enumerate() {
        // Do not carry machine-wide state over a change to immutable files.
        // Run the full warm transition sequence through the live facts only.
        let (x, y, z) = (
            MachineCache::new(),
            MachineCache::new(),
            MachineCache::new(),
        );
        let (old, new, oracle) = if index <= 20 {
            (&a, &b, &independent)
        } else {
            (&x, &y, &z)
        };
        for threshold in [DIRECT_FROM_CORES, 1, usize::MAX] {
            with_general_from(threshold, || {
                for n in [0, 1, 2, 4, 6, 7, 8, 9, 10, 12, 20, usize::MAX] {
                    for flags in 0..4 {
                        let k = Kernels {
                            avx2: flags & 1 != 0,
                            clmul: flags & 2 != 0,
                            ..Kernels::scalar()
                        };
                        let r = recording(fs);
                        let s = recording(fs);
                        let decision = before(n, k, fs, old);
                        assert_eq!(
                            direct_workers_read(n, k, &r, new),
                            decision,
                            "case {index} n={n} flags={flags}"
                        );
                        if n >= threshold.max(2) && general_kernels(k) {
                            let t = oracle.target(&s);
                            let q = cpu_quota(&s);
                            assert_eq!(
                                whole_output_workers(
                                    n,
                                    k,
                                    &Machine {
                                        target: t,
                                        quota: q,
                                        ..Default::default()
                                    }
                                ),
                                decision
                            );
                        }
                        assert_eq!(r.read.into_inner(), s.read.into_inner(), "case {index}");
                        decisions += 1;
                        eligible += usize::from(decision.is_some());
                    }
                }
            });
        }
        assert_eq!(Machine::read(fs, old), Machine::read(fs, new));
    }
    println!(
        "decisions {decisions} eligible={eligible} fixtures={}",
        files.len()
    );
    let fs = recording(&base);
    let c = MachineCache::new();
    with_plan(Plan::Workers(10), || {
        assert_eq!(direct_workers_read(10, capable(), &fs, &c), None)
    });
    let unpinned = Machine::of(10, 2, 20 << 20);
    for m in [
        unpinned.clone(),
        unpinned.clone().pinned(10),
        unpinned.clone().cores(8),
        Machine::default(),
        Machine {
            quota: Quota::Unknown,
            ..unpinned.clone()
        },
    ] {
        with_machine(m, || {
            for n in [1, 8, 10, 20] {
                assert_eq!(
                    before(n, capable(), &fs, &c),
                    direct_workers_read(n, capable(), &fs, &c)
                );
            }
        });
    }
    assert!(fs.read.into_inner().is_empty());
}
