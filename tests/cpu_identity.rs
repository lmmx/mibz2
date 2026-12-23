//! No production decision in the library may depend on the CPU's vendor, family, model or
//! name (owner direction, 17 December 2026; docs/journal/decisions.md). The dispatch reads
//! general properties alone: the instruction sets, physical cores, cache size, affinity,
//! quota and the input. These tests fail if identity returns: a read of `/proc/cpuinfo` or
//! of the CPUID leaves outside the instruction-set checks, a vendor, family, model or name
//! anywhere in the library's non-test code, an identity-reading dependency, or an identity
//! field in the machine facts the dispatch reads.

use std::path::{Path, PathBuf};

/// Text that reads, names or matches a CPU's identity. Instruction-set detection
/// (`is_x86_feature_detected!`, `std::arch::is_aarch64_feature_detected!`) is a general
/// property and allowed.
const IDENTITY: &[&str] = &[
    "cpuinfo",
    "vendor_id",
    "model name",
    "model_name",
    "cpu family",
    "cpu_family",
    "GenuineIntel",
    "AuthenticAMD",
    "HygonGenuine",
    "CentaurHauls",
    "cpuid",
    "CpuId",
    "CPUID",
    "brand_string",
    "modalias",
    "MIDR_EL1",
    "midr",
    "i9-",
    "i7-",
    "10900",
    "Comet Lake",
    "Ryzen",
    "EPYC",
    "Xeon",
    "Graviton",
    "Neoverse",
    "SERVICE_NAME",
    "SERVICE_CPU",
    "service_target",
    "i9_profile",
    "measured_i9",
    "may_be_i9",
    "i9_cpus",
];

/// Crates that read a CPU's identity
const IDENTITY_CRATES: &[&str] = &["raw-cpuid", "cpuid", "sysinfo", "cpu-model", "procfs"];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Whether a file is compiled only under `cfg(test)`: its parent module declares it so
fn test_only(path: &Path, files: &[(PathBuf, String)]) -> bool {
    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
        return false;
    };
    let decl = format!("mod {stem};");
    files.iter().any(|(_, text)| {
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        lines.iter().enumerate().any(|(i, l)| {
            (*l == decl || l.ends_with(&format!(" {decl}")))
                && lines[..i]
                    .iter()
                    .rev()
                    .take_while(|a| a.starts_with("#["))
                    .any(|a| a.starts_with("#[cfg(test)]"))
        })
    })
}

/// `text` without comments and without items under `#[cfg(test)]`: the code a release
/// build compiles. Strings stay (a path or a name in one is code).
fn production(text: &str) -> String {
    let mut out = String::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let t = line.trim();
        if t == "#[cfg(test)]" {
            // the attributed item: to its end at brace depth 0, or its `;`
            let mut depth = 0i64;
            let mut opened = false;
            for l in lines.by_ref() {
                let code = strip_comment(l);
                for c in code.chars() {
                    match c {
                        '{' => {
                            depth += 1;
                            opened = true;
                        }
                        '}' => depth -= 1,
                        _ => {}
                    }
                }
                if (opened && depth <= 0) || (!opened && code.trim_end().ends_with(';')) {
                    break;
                }
            }
            continue;
        }
        if t.starts_with("//") {
            continue;
        }
        out.push_str(strip_comment(line));
        out.push('\n');
    }
    out
}

/// A line's code before a trailing `//` comment (outside a string)
fn strip_comment(line: &str) -> &str {
    let b = line.as_bytes();
    let mut in_str = false;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' if in_str => i += 1,
            b'"' => in_str = !in_str,
            b'/' if !in_str && b.get(i + 1) == Some(&b'/') => return &line[..i],
            _ => {}
        }
        i += 1;
    }
    line
}

fn hits(code: &str) -> Vec<&'static str> {
    IDENTITY
        .iter()
        .copied()
        .filter(|w| code.contains(w))
        .collect()
}

#[test]
fn the_scanner_finds_identity() {
    let bad = "fn f(fs: &dyn Fs) -> bool {\n    \
               fs.read(\"/proc/cpuinfo\").map_or(false, |s| s.contains(\"GenuineIntel\"))\n}\n";
    assert_eq!(hits(&production(bad)), ["cpuinfo", "GenuineIntel"]);
    let cpuid = "let r = unsafe { std::arch::x86_64::__cpuid(0) };\n";
    assert_eq!(hits(&production(cpuid)), ["cpuid"]);
    // comments and test items are not production code
    let ok = "/// on the i9-10900K\nfn g() {} // GenuineIntel\n#[cfg(test)]\nmod t {\n    \
              fn h() { let _ = \"/proc/cpuinfo\"; }\n}\nfn after() {}\n";
    let code = production(ok);
    assert_eq!(hits(&code), Vec::<&str>::new(), "{code}");
    assert!(
        code.contains("fn g()") && code.contains("fn after()"),
        "{code}"
    );
    // a URL in a string is not a comment
    assert_eq!(
        strip_comment("let u = \"http://x\"; // y"),
        "let u = \"http://x\"; "
    );
}

#[test]
fn the_library_reads_no_cpu_identity() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut paths = Vec::new();
    rust_files(&root.join("src"), &mut paths);
    paths.sort();
    let files: Vec<(PathBuf, String)> = paths
        .into_iter()
        .map(|p| {
            let t = std::fs::read_to_string(&p).unwrap();
            (p, t)
        })
        .collect();
    let mut found = Vec::new();
    let mut scanned = 0;
    for (path, text) in &files {
        if test_only(path, &files) {
            continue;
        }
        let code = production(text);
        scanned += code.len();
        for w in hits(&code) {
            found.push(format!(
                "{}: {w}",
                path.strip_prefix(root).unwrap().display()
            ));
        }
    }
    assert!(found.is_empty(), "CPU identity in the library: {found:#?}");
    // the scan covered the dispatch (nothing it decides on was taken for test code)
    let parallel = production(&std::fs::read_to_string(root.join("src/parallel.rs")).unwrap());
    for item in [
        "pub fn trimmed(",
        "fn pinned_one_a_core(",
        "fn shared_cores(",
        "pub fn whole_output_workers(",
        "fn general_kernels(",
        "pub fn read(",
    ] {
        assert!(parallel.contains(item), "{item} not scanned");
    }
    assert!(scanned > 500_000, "{scanned} bytes scanned");
}

#[test]
fn no_dependency_reads_cpu_identity() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    for line in manifest.lines() {
        let name = line.split(['=', ' ']).next().unwrap_or("").trim();
        assert!(!IDENTITY_CRATES.contains(&name), "{line}");
    }
}

/// The machine facts the dispatch reads hold no identity: physical cores, CPUs and an L3
/// for the affinity and the machine, and the quota
#[test]
fn the_machine_facts_hold_no_identity() {
    let m = mibz2::parallel::Machine::of(10, 2, 20 << 20);
    let facts = format!("{m:?}");
    for w in ["cpu:", "name", "vendor", "family", "model", "Intel", "AMD"] {
        assert!(!facts.contains(w), "{w} in {facts}");
    }
    let t = m.target.clone().unwrap();
    let mibz2::parallel::Topology { phys, logical, l3 } = t;
    assert_eq!((phys, logical, l3), (10, 20, 20 << 20));
}
