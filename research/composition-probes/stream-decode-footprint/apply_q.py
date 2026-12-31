"""Apply Q to an uninstrumented, disposable release export only."""
import shutil
import sys
import subprocess
from pathlib import Path

from stage import HERE, ROOT, insert


def change(path):
    assert path.resolve() != ROOT
    op = path / "src/open.rs"
    test = path / "src/settled_ranks_test.rs"
    tour = path / "src/open/out_tail_tour.rs"
    parent = tour.with_suffix("")
    parent.mkdir(exist_ok=True)
    shutil.copyfile(HERE / "retired.rs", parent / "retired.rs")
    with tour.open("a") as f:
        f.write("""
#[cfg(all(feature = "settled-ranks", feature = "spell-inline-long", target_arch = "x86_64"))]
mod retired;
""")
    insert(op, "        if settle {", """        #[cfg(feature = "spell-inline-long")]
        if settle && self.predecessor.is_none() && self.extra.is_empty() {
            if let Some(crc) = self.tour.retired(
                &mut self.edges[..stats.retained],
                mark, bits, &self.inline16, &self.lens, &self.spelling, n,
                &mut out, rle_runs, k, queues,
            ) {
                if crc.is_none() {
                    self.walk(n, stats.retained, mark, bits, &mut out);
                }
                return Some((out, crc));
            }
        }""", start="fn run_ranks(")
    # Distinguish recoveries on intact tables from actual reconstructions.
    insert(test, "struct Rng(u64);", """thread_local! {
    static REUSED: Cell<usize> = const { Cell::new(0) };
}
pub(crate) fn reused() {
    REUSED.set(REUSED.get() + 1);
}
""")
    s = test.read_text()
    s = s.replace("its table spent,\\n/// and the table is built again from the same queues".replace("\\n", "\n"),
                  "then\\n/// uses either intact links or a table rebuilt from intact queues".replace("\\n", "\n"))
    s = s.replace("fn settled_ranks_build_again_after_a_spent_walk() {",
                  "fn settled_ranks_recover_after_expansion() {\n    REUSED.set(0);")
    assert s.count("assert_eq!(built, [ROUTES, ROUTES - 1]);") == 1
    s = s.replace("assert_eq!(built, [ROUTES, ROUTES - 1]);",
                  """assert_eq!(built[0], ROUTES);
        assert_eq!(built[1] + REUSED.get(), ROUTES - 1);
        eprintln!("rebuilt {} intact {}",built[1],REUSED.get());""")
    test.write_text(s)
    subprocess.run(["rustfmt", "--edition=2021", "--config", "skip_children=true",
                    op, test, tour], cwd=path, check=True)


if __name__ == "__main__":
    change(Path(sys.argv[1]))
