// Appended to the existing, safe R1 diagnostic. Only the check pass runs.
mod count;
thread_local! {
    static SMALL: bool = std::env::var_os("R1_SAMPLE").is_some();
    static BILL: Cell<[usize;6]> = const {Cell::new([0;6])};
}
fn record(tag: usize, fields: &[usize]) -> Vec<usize> {
    if SMALL.with(|s| *s) {
        use std::io::Write;
        let mut trace = std::io::stdout().lock();
        write!(trace, "{tag}").unwrap();
        for x in fields {
            write!(trace, " {x}").unwrap();
        }
        writeln!(trace).unwrap();
    }
    count::counts(tag, fields)
}

fn audit_visit(base: usize, lo: usize, hi: usize, clean: u8, before: usize) {
    let grant = record(20, &[base, lo, hi, usize::from(clean)])[0];
    assert_eq!(TALLY.get()[0] - before, grant);
    let mut n = BILL.get();
    n[0] += 1;
    n[1] += grant;
    BILL.set(n);
}

pub(crate) fn audit_call<T>(marks: &[u8], data: &[u8], run: impl FnOnce() -> T) -> T {
    if !active() {
        return run();
    }
    let mut xs = Vec::with_capacity(marks.len() + data.len() + 1);
    xs.push(marks.len());
    xs.extend(marks.iter().chain(data).map(|&v| v as usize));
    let c = record(21, &xs);
    let before = TALLY.get();
    let result = run();
    let after = TALLY.get();
    assert_eq!(after[2] - before[2], c[1], "body executions");
    assert_eq!(after[1] - before[1], c[2], "groups skipped");
    let mut n = BILL.get();
    n[2] += 1;
    n[3] += c[0];
    n[4] += c[1];
    n[5] += c[2];
    BILL.set(n);
    result
}

pub(crate) fn bill(index: usize) {
    let [visits, issued, calls, groups, reached, skips] = BILL.replace([0; 6]);
    if !SMALL.with(|s| *s) {
        println!("{index}\t{visits}\t{issued}\t{calls}\t{groups}\t{reached}\t{skips}");
    }
}

pub(crate) fn verify_recovery(used: bool) {
    let row = BILL.replace([0; 6]);
    if used {
        assert!(row.iter().all(|&x| x > 0));
    } else {
        assert_eq!(row, [0; 6]);
    }
}
