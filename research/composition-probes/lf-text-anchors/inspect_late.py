"""Check the late exploratory binaries made by Rust 1.90 and GNU objdump."""
from collections import Counter
from hashlib import sha256
from pathlib import Path
import re
import subprocess

root = Path(__file__).resolve().parents[3] / "target"
common = ("mibz2::jump::run", "mibz2::jump::prepare", "mibz2::jump::Pages::finish",
          "mibz2::jump::landing::Plan::make", "mibz2::jump::Jump<_>::fill",
          "mibz2::placed::contiguous::budget::attempt_budget",
          "mibz2::runs::front_compact", "mibz2::crc::clmul_update",
          "mibz2::open::out_tail_tour::program::Program::emit",
          "mibz2::open::out_tail_tour::Arena::chase_pages",
          "mibz2::open::out_tail_tour::spell_inline_long_avx2")
sample = "mibz2::jump::Jump<_>::sample"
for name, keep in [
    ("pruned", ("frontier::pruned::Adaptive::chain", "frontier::pruned::Adaptive::sample")),
    ("schedule", ("frontier::pruned::schedule::build", "frontier::pruned::schedule::chain",
                  "frontier::pruned::Adaptive::sample")),
    ("landing", ("frontier::landing::Plan::make", "frontier::landing::Plan::write",
                 "frontier::Jump<_>::sample")),
    ("fast16", tuple("fast16::Table::" + s for s in ["new", "batch", "sample", "write"])),
    ("jump-final/target/release/mibz2", common),
    ("jump-query/target/release/mibz2", common + (sample,)),
]:
    path = root / name
    print(name, sha256(path.read_bytes()).hexdigest(),
          "+popcnt" if name == "fast16" else "generic")
    asm = subprocess.check_output(["objdump", "-dC", "--no-show-raw-insn", path], text=True)
    seen = set()
    for body in asm.split("\n\n"):
        label = body.split("\n", 1)[0].split(" <", 1)[-1].removesuffix(">:")
        if label not in keep:
            continue
        seen.add(label)
        op = Counter(re.findall(r"^\s+[0-9a-f]+:\s+(\w+)", body, re.M))
        calls = re.findall(r"call\s+[0-9a-f]+ <(mibz2::[^\n]+)>", body)
        calls = [s for s in calls if any(x in s for x in
                 ["jump::", "attempt_budget", "clmul", "decode_parallel_shaped", "spell_inline_long"])]
        pclmul = sum(n for k, n in op.items() if "pclmul" in k)
        print(label, sha256(body.encode()).hexdigest(), op.total(), "instructions",
              "popcnt", op["popcnt"], "pclmul", pclmul, "selected_calls", ",".join(calls) or "-")
        if label == "fast16::Table::sample":
            assert op["popcnt"]
        if label == "mibz2::crc::clmul_update":
            assert pclmul
        if label == "mibz2::jump::prepare" and sample in keep:
            assert calls.count(sample) == 2 and calls.count(common[3]) >= 2
        if label == "mibz2::jump::run":
            assert common[5] in calls and "mibz2::decode_parallel_shaped" in calls
    assert set(keep) == seen, set(keep) - seen
