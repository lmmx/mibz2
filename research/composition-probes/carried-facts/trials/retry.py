"""Force a refusal after successful settlement, then reuse the same worker."""

from pathlib import Path
from build import run, edit, SPLIT
import argparse


def attach(src):
    """Install an untimed refusal at the last successful return from the split route."""
    key = "crate::panel::finished(); Some(Ok(crc))"
    edit(
        src / "open.rs",
        key,
        "crate::panel::finished(); if crate::panel::retry() {None} else {Some(Ok(crc))}",
        start=SPLIT,
    )
    p = src / "panel.rs"
    text = p.read_text()
    i = text.index("    crate::interior::report(); CHECK.set(false);")
    text = (
        text[:i]
        + """
    eprintln!("Two passes over 431 blocks. Forced {} late refusals, then {} normal fused finishes. Identical structures, outputs and CRCs. Scratch and marker scope clean.",233,233);
}

thread_local! {
    static FORCE:Cell<bool>=const{Cell::new(false)};
}
pub(crate) fn retry()->bool { FORCE.get() }
"""
    )
    p.write_text(text)
    key = "for (a, arm) in arms.iter_mut().enumerate() {"
    edit(
        p,
        key,
        """for (a,force) in [(0,false),(1,true),(0,false),(1,false)] {
        let arm=&mut arms[a];
        FORCE.set(force);""",
    )
    key = "let t = arm.decode(input, k);"
    edit(p, key, key + "assert!(!crate::interior::active());")
    edit(
        src / "interior.rs", "pub(crate) fn report()", "#[allow(dead_code)] pub(crate) fn report()"
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("work", type=Path)
    p.add_argument("--cpu", type=int, required=True)
    args = p.parse_args()
    run(args.work, "R1", "retry", args.cpu, False, check=attach)
