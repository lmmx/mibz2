"""Generate the comparison from a private source tree. No checkout edits."""

from pathlib import Path

HERE = Path(__file__).resolve().parent
STOCK = "self.induced_out_scratch_flat_with::<Narrow>(ns, n, thin, stats, most, scratch_out)"
GAP = "self.induced_hole(ns, n, thin, stats, most, scratch_out)"

# Use the same prologue and exactly the same dictionary sealer as stock.
# The one-address-per-node bound includes a provisional gap after the last node.
REDUCER = """
        if most > 65533 {
            return None;
        }
        let mut tape = tape;
        let (raw, rest) = arena.split_at_mut(4 * (most + 1));
        let (a, _) = raw.as_chunks_mut::<4>();
        let (x, y, h, t) = hole_form(strips_raw, image_order, n, a, rest)?;
        stats.spirals = false;
        stats.open_nodes = t;
        let (x, y, h) = hole_reduce(a, x, y, h, n, &mut tape, &mut stats.steps)?;
        let head = hole_release(a, x, y, h, stats.retained as u32) as u32;
        let live_nodes_words = 4 * (t + 1);
"""


def once(code, before, after):
    """Replace one and only one string, failing closed on source drift."""
    if code.count(before) != 1:
        raise ValueError(f"expected one occurrence of {before!r}")
    return code.replace(before, after)


def insert_gap(code):
    """Specialise the stock sealer for a single predecessor and the returned head."""
    header = "    fn induced_out_scratch_flat_with<L: Links>"
    l = code.index(header)
    r = code.index("\n}\n\nstruct FlatSliceElim", l)
    m = code[l:r]
    a = m.index("        let mut e = FlatSliceElim::<L>")
    b = m.index("        // " + chr(96) + "hdr" + chr(96), a)
    m = once(m[:a] + REDUCER + m[b:], header, "    fn induced_hole").replace("L::", "Narrow::")
    m = once(m, "let mut id = Narrow::next(live, 0, 0);", "let mut id = head;")
    return code[:r] + "\n\n" + m + code[r:] + "\n" + (HERE / "hole.rs").read_text()


def patch(src: Path, gap: bool, timed: bool):
    """Change only the staged library copy selected for this arm."""
    file = src / "open/endpoint/out_scratch_flat.rs"
    code = file.read_text()
    if gap:
        code = insert_gap(code)
    call = GAP if gap else STOCK
    if timed:
        with (src / "lib.rs").open("a") as lib:
            lib.write("\n" + (HERE / "meter.rs").read_text())
        call = (
            """
            let then = std::time::Instant::now();
            let ans = """
            + call
            + """;
            let ns_time = then.elapsed().as_nanos() as u64;
            crate::meter::add([
                ns_time, 1, ans.is_some() as u64, ns as u64, n as u64,
                stats.open_nodes as u64, stats.steps as u64, stats.retained as u64
            ]);
            ans"""
        )
    if gap or timed:
        file.write_text(once(code, STOCK, call))


def driver(main: str, arm: str, timed: bool):
    """Keep the borrowed consumer and make a worker panic fatal to the study."""
    # Each binary refuses the other arm's label. Fatal even for a recovered worker panic.
    main = once(
        main,
        "fn main() -> io::Result<()> {",
        """fn main() -> io::Result<()> {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        hook(info);
        std::process::exit(103);
    }));""",
    )
    main = once(main, '"real-default" | "paid-lend" | "paid-stream" | "paid-whole"', f'"{arm}"')
    if timed:
        main = once(
            main,
            "    let start = Instant::now();",
            """    let warm_calls = mibz2::meter::take();
    let start = Instant::now();""",
        )
        main = once(
            main,
            "    let checked = verify(data, threads, arm, &reference)?;",
            """    let counters = mibz2::meter::take();
    let checked = verify(data, threads, arm, &reference)?;
    assert_eq!(warm_calls[1..], counters[1..]);
    assert_eq!(mibz2::meter::take()[1..], counters[1..]);""",
        )
        main = once(
            main,
            '    let extra = "";',
            r"""    let extra = format!(r#","counters":{:?}"#, counters);""",
        )
    # ru_maxrss can include the launcher's private pages before exec.
    main = once(
        main,
        '    println!(\n        r#"{{"observed"',
        r"""    let status = std::fs::read_to_string("/proc/self/status")?;
    let peak_kib: u64 = status.lines().find_map(|s| s.strip_prefix("VmHWM:"))
        .unwrap().trim().strip_suffix(" kB").unwrap().trim().parse().unwrap();
    println!(
        r#"{{"child_peak_kib":{peak_kib},"observed" """.rstrip(),
    )
    return main
