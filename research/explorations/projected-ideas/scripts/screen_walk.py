"""Screen walk-level ideas on every recorded Open walk (research/distillate's `walk` logs).

For each variant: transform each block's log with xform (log in, log out), project it with
research/projectors' latency projector on the i9 model, warm (--passes 2) with the stream
prefetcher, and write one TSV row a block: estimate, span, loads by level, and DRAM traffic.

  python3 screen_walk.py LOGDIR XFORM PROJECTORS OUT.tsv VARIANT...
"""

import os, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

VARIANTS = {
    "base": [],
    # a1: RLE1 + CRC settled inside the spelling pass: the settle pass's rereads of out disappear
    "settle_fused": ["drop:stage=settle"],
    # a2: spelling straight from the chase's batches: no code pages in out's tail, no evacuation
    "no_pages": ["drop:stage=page", "drop:stage=evac", "drop:stage=spell,region=out,kind=load"],
    # a3: three-byte links (every block, no row cut)
    "links24": ["pscale:links=3/4"],
    "links16": ["pscale:links=1/2"],
    # a8: anchors removed (lanes started without replacing anchor links)
    "no_anchor": ["drop:stage=anchor", "drop:stage=restore"],
    # c1: decoding into a consumer: the head's output lives in a 64 KiB ring (tiles consumed in
    # place); code pages keep their own buffer
    "ring64k": [
        "ring:stage=spell|long|settle,region=out,kind=store:65536",
        "ring:stage=settle,region=out,kind=load:65536",
    ],
    # a9: long words not copied: long-word stores to out disappear (their bytes come from the
    # dictionary by reference: a tape consumer)
    "tape_only": [
        "drop:stage=spell,region=out,kind=store",
        "drop:stage=long",
        "drop:stage=settle",
        "drop:stage=spell,region=slots",
        "drop:stage=evac",
    ],
    # c2 bound: the walk produces the Program tape only (chase + pages), nothing spelled
    "chase_only": ["drop:stage=spell", "drop:stage=long", "drop:stage=settle", "drop:stage=evac"],
    # a3: one-byte codes on the page tape (Neon 6): the tape, and its evacuated copy, half the size
    "pages_u8": [
        "scale:stage=page,region=out,off={PM}-4000000:1/2",
        "scale:stage=spell,region=out,kind=load,off={PM}-4000000:1/2",
        "scale:stage=evac,region=out,kind=load,off={PM}-4000000:1/2",
        "scale:stage=evac,region=links,kind=store:1/2",
        "scale:stage=spell,region=links:1/2",
    ],
    # a2 part: pages in a buffer of their own: no evacuation (the copy into the dead links)
    "no_evac": ["drop:stage=evac"],
    # a7: write-combined spelling: each output line stored once, whole
    "spell_lines": ["lines:stage=spell|long,region=out"],
    # decomposition of no_pages
    "no_page_stage": ["drop:stage=page"],
    "no_code_reads": ["drop:stage=spell,region=out,kind=load", "drop:stage=spell,region=links"],
    # a2 realised as a tape in its own L1-sized ring: pages written and read back within 32 KiB
    # a2b: tape pages software-prefetched one page ahead: code reads served from L1 (an upper
    # bound: the prefetches' own fills are not in the log)
    "pages_prefetch": [
        "ring:stage=spell,region=out,kind=load,off={PM}-4000000:4096",
        "ring:stage=spell,region=links:4096",
    ],
    "pages_ring": [
        "ring:stage=page,region=out,off={PM}-4000000:32768",
        "ring:stage=spell,region=out,kind=load,off={PM}-4000000:32768",
        "drop:stage=evac",
        "drop:stage=spell,region=links",
    ],
}


def page_min(path):
    """Return the first offset of the code-page tail in out."""
    sys.path.insert(0, os.path.dirname(__file__))
    from dstl import read

    h, r = read(path)
    ob, on = h["regions"]["out"]
    st = {v: k for k, v in h["stages"].items()}
    m = (r["addr"] >= ob) & (r["addr"] < ob + on) & (r["stage"] == st["page"])
    return int(r["addr"][m].min() - ob)


LAT = re.compile(r"estimate\t(\d+) cycles")
SPAN = re.compile(r"span\t(\d+) loads, (\d+) cycles")


def run(logdir, xform, proj, variant, name, tmp):
    """Transform one block's log for a variant, project it, return a TSV row."""
    src = os.path.join(logdir, name)
    ops = VARIANTS[variant]
    if any("{PM}" in o for o in ops):
        pm = page_min(src)
        ops = [o.replace("{PM}", str(pm)) for o in ops]
    scale = [o.split(":", 1)[1] for o in ops if o.startswith("pscale:")]
    ops = [o for o in ops if not o.startswith("pscale:")]
    path = src
    if ops:
        path = os.path.join(tmp, f"{variant}-{name}")
        subprocess.run([xform, "apply", src, path] + ops, check=True)
    args = [proj, "latency", path, "--passes", "2", "--prefetch", "stream"]
    for s in scale:
        args += ["--scale", s]
    out = subprocess.run(args, check=True, capture_output=True, text=True).stdout
    if path != src:
        os.remove(path)
    est = int(LAT.search(out).group(1))
    span = SPAN.search(out)
    lv = [0, 0, 0, 0]
    hdr = None
    for line in out.splitlines():
        f = line.split("\t")
        if f[0] == "stage":
            hdr = f
            continue
        if hdr and len(f) == len(hdr) and f[0] not in ("stage",):
            for k, col in enumerate(["L1", "L2", "L3", "DRAM"]):
                lv[k] += int(f[hdr.index(col)])
    return [
        variant,
        name.replace("block", "").replace(".dstl", ""),
        est,
        int(span.group(1)),
        int(span.group(2)),
    ] + lv


def main():
    """Screen every variant named on the command line over all logs."""
    logdir, xform, proj, outp = sys.argv[1:5]
    variants = sys.argv[5:]
    names = sorted(os.listdir(logdir), key=lambda s: int(s[5:-5]))
    tmp = tempfile.mkdtemp(dir=os.environ.get("TMPDIR"))
    with open(outp, "a") as f, ThreadPoolExecutor(4) as ex:
        if f.tell() == 0:
            f.write("variant\tblock\testimate_cycles\tspan_loads\tspan_cycles\tL1\tL2\tL3\tDRAM\n")
        for v in variants:
            for row in ex.map(lambda n: run(logdir, xform, proj, v, n, tmp), names):
                f.write("\t".join(map(str, row)) + "\n")
            f.flush()
            print("done", v, flush=True)


if __name__ == "__main__":
    main()
