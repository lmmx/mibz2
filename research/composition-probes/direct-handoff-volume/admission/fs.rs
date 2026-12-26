// Private all-online Linux filesystem fixture in place of physical files.
// The production Fs interface, cache, topology and quota discovery are unchanged.
static FILES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static DIRS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[doc(hidden)]
pub fn discovery_counts() -> (usize, usize) {
    use std::sync::atomic::Ordering::SeqCst;
    (FILES.swap(0, SeqCst), DIRS.swap(0, SeqCst))
}

impl Fs for RealFs {
    fn read(&self, path: &str) -> std::io::Result<String> {
        FILES.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        match path {
            "/proc/self/status" => Ok("Cpus_allowed_list:\t0-19\n".into()),
            "/proc/self/cgroup" => Ok("0::/user.slice/u/app\n".into()),
            "/proc/self/mountinfo" => {
                Ok("30 22 0:26 / /sys/fs/cgroup rw - cgroup2 cgroup2 rw\n".into())
            }
            "/sys/devices/system/cpu/online" | "/sys/devices/system/cpu/present" => {
                Ok("0-19\n".into())
            }
            "/sys/fs/cgroup/cgroup.type"
            | "/sys/fs/cgroup/cpu.max"
            | "/sys/fs/cgroup/user.slice/cpu.max"
            | "/sys/fs/cgroup/user.slice/u/cpu.max"
            | "/sys/fs/cgroup/user.slice/u/app/cpu.max" => Err(std::io::ErrorKind::NotFound.into()),
            _ => {
                let (cpu, key) = path
                    .strip_prefix("/sys/devices/system/cpu/cpu")
                    .and_then(|s| s.split_once('/'))
                    .unwrap_or_else(|| panic!("unexpected path {path}"));
                let i: u32 = cpu.parse().unwrap();
                assert!(i < 20);
                match key {
                    "topology/core_id" => Ok(format!("{}\n", i % 10)),
                    "topology/physical_package_id" => Ok("0\n".into()),
                    "cache/index3/level" => Ok("3\n".into()),
                    "cache/index3/size" => Ok("20480K\n".into()),
                    _ => panic!("unexpected file {path}"),
                }
            }
        }
    }

    fn is_dir(&self, path: &str) -> bool {
        DIRS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        assert!(matches!(
            path,
            "/sys/fs/cgroup"
                | "/sys/fs/cgroup/user.slice"
                | "/sys/fs/cgroup/user.slice/u"
                | "/sys/fs/cgroup/user.slice/u/app"
        ));
        true
    }
}
