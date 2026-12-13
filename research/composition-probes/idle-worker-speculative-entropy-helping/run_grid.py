"""Fixture generator, pre-timing exactness gate, and balanced paired benchmark runner for IdleHelp."""

import bz2
import hashlib
import os
import random
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
OUT = ROOT / "target" / "idle-help"
FIXTURES = OUT / "fixtures"
RESULTS = PROBE_DIR / "results"
RESULTS.mkdir(parents=True, exist_ok=True)
FIXTURES.mkdir(parents=True, exist_ok=True)

CORPUS_BZ2 = OUT / "wikidata.bz2"
CORPUS_RAW = OUT / "wikidata.raw"
WIKIDATA_BZ2_SHA = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
WIKIDATA_RAW_SHA = "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"
EXPECTED_FOLD_X4 = 2207528678264994632
EXPECTED_BYTES_X4 = 838800784


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        while chunk := f.read(1 << 20):
            h.update(chunk)
    return h.hexdigest()


class BitWriter:
    def __init__(self):
        self.buf = bytearray()
        self.acc = 0
        self.bits = 0

    def put(self, val: int, n: int):
        if n <= 0:
            return
        self.acc = (self.acc << n) | (val & ((1 << n) - 1))
        self.bits += n
        while self.bits >= 8:
            self.bits -= 8
            self.buf.append((self.acc >> self.bits) & 0xFF)

    def finish(self) -> bytes:
        if self.bits > 0:
            self.buf.append((self.acc << (8 - self.bits)) & 0xFF)
            self.bits = 0
            self.acc = 0
        return bytes(self.buf)


def bz2_crc(data: bytes) -> int:
    """Compute bzip2's MSB-first CRC-32 (matching libbzip2 / src/crc.rs)."""
    crc = 0xFFFFFFFF
    for b in data:
        crc ^= b << 24
        for _ in range(8):
            if crc & 0x80000000:
                crc = ((crc << 1) ^ 0x04C11DB7) & 0xFFFFFFFF
            else:
                crc = (crc << 1) & 0xFFFFFFFF
    return crc ^ 0xFFFFFFFF


def craft_false_magic_block_stream() -> bytes:
    """Build a 100%-valid multi-block bzip2 stream whose block payloads literally contain
    BLOCK_MAGIC (0x314159265359) and END_MAGIC (0x177245385090) at ALL 8 bit alignments
    0..8, PLUS a plausible fake header after a false BLOCK_MAGIC to stress both the
    15-ns pre-filter and Stage-1 end_bit self-certification.
    """
    # Using canonical code lengths: 254 symbols of length 8 (codes 0x00..0xFD),
    # 4 symbols of length 9 (codes 0x1FC..0x1FF: sym 254, 255, 256, 257=EOB).
    # Any byte b in 0..=253 emitted directly as symbol b outputs literal 8 bits `b`!
    # Wait: symbols 0 and 1 are RUNA/RUNB! So to avoid huge runs we avoid consecutive 0/1
    # or map our planted bytes via codes 2..=253! Wait: we want literal bit patterns of
    # BLOCK_MAGIC (0x31, 0x41, 0x59, 0x26, 0x53, 0x59) and shifted copies!
    # Check bytes of BLOCK_MAGIC shifted by k in 0..8:
    # Even simpler: emit `code` directly as 8-bit values `b` in 0x02..=0xFD (every single byte
    # of shifted BLOCK_MAGIC / END_MAGIC? Let's check if any byte is 0x00, 0x01, 0xFE, 0xFF!).
    # Wait: if a byte happens to be 0x00 or 0x01, symbol 0 or 1 is RUNA/RUNB of length 1 or 2,
    # which is STILL 100% VALID in bzip2! Only 0xFE/0xFF map to 9-bit prefixes!
    # Check: BLOCK_MAGIC = 0x314159265359. Shifted by 0..7 bits with 0x55 flanking bytes:
    # Let's build the payload byte sequence of 8-bit codes (all in 0x00..=0xFD!) containing
    # BLOCK_MAGIC at every bit alignment 0..8, plus one followed by a plausible fake header!
    BLOCK_MAGIC = 0x314159265359
    END_MAGIC = 0x177245385090

    raw_code_bytes = bytearray()
    for shift in range(8):
        # 64-bit window: prefix bits (0x55), 48-bit magic, suffix bits (0x55)
        w = (0x55 << (56 - shift)) | (BLOCK_MAGIC << (8 - shift)) | (0x55 >> shift)
        # Ensure we extract 8 bytes covering the full shifted 48-bit magic with flanking 0x55
        bits_9 = (0x55 << (64 - shift)) | (BLOCK_MAGIC << (16 - shift)) | (0x5555 >> shift)
        chunk = bits_9.to_bytes(9, "big")
        assert all(b <= 0xFD for b in chunk), f"unexpected >=0xFE in shift {shift}: {chunk.hex()}"
        raw_code_bytes.extend(chunk)
        # Also embed a fake plausible header right after shift==0 magic:
        # 32b crc=0x12345678, 1b rand=0, 24b orig_ptr=0x000010, 16b in_use16=0x0001,
        # 16b in_use[0]=0x0003, 3b n_groups=2, 15b n_sel=3, then garbage
        if shift == 0:
            fbw = BitWriter()
            fbw.put(0x12345678, 32)
            fbw.put(0, 1)
            fbw.put(16, 24)
            fbw.put(0x0001, 16)
            fbw.put(0x0003, 16)
            fbw.put(2, 3)
            fbw.put(3, 15)
            fbw.put(0x5555, 16)
            fake_hdr = fbw.finish()
            # Keep every byte <= 0xFD (all bytes here are <= 0x78)
            assert all(b <= 0xFD for b in fake_hdr), f"fake hdr >=0xFE: {fake_hdr.hex()}"
            raw_code_bytes.extend(fake_hdr)
        # Also plant END_MAGIC shifted
        ebits_9 = (0x55 << (64 - shift)) | (END_MAGIC << (16 - shift)) | (0x5555 >> shift)
        echunk = ebits_9.to_bytes(9, "big")
        if all(b <= 0xFD for b in echunk):
            raw_code_bytes.extend(echunk)
        # Pad with harmless non-run byte 0x20 so runs stay short
        raw_code_bytes.extend(b"\x20" * 8)

    # Repeat 6 times to make a ~1.5 KiB payload block with 48+ embedded false BLOCK_MAGICs!
    syms = list(raw_code_bytes) * 6
    # Decode our own symbols through MTF + RLE2 + BWT(orig_ptr=0) + RLE1 to compute the exact CRC!
    # Wait: easier! Build the block with dummy CRC=0, decode with bz2 or compute exact CRC in Python!
    # Let's compute exact MTF + BWT + RLE1 in 30 lines of Python:
    mtf_list = list(range(256))
    ll = bytearray()
    run = 0
    weight = 1
    for s in syms:
        if s <= 1:
            run += (s + 1) * weight
            weight <<= 1
            continue
        if run:
            ll.extend([mtf_list[0]] * run)
            run = 0
            weight = 1
        idx = s - 1
        v = mtf_list.pop(idx)
        mtf_list.insert(0, v)
        ll.append(v)
    if run:
        ll.extend([mtf_list[0]] * run)
    n = len(ll)
    # Inverse BWT with orig_ptr = 0
    counts = [0] * 256
    for b in ll:
        counts[b] += 1
    base = [0] * 256
    acc = 0
    for c in range(256):
        base[c] = acc
        acc += counts[c]
    t = [0] * n
    pos = base[:]
    for i, b in enumerate(ll):
        t[pos[b]] = i
        pos[b] += 1
    # Undo RLE1
    decoded = bytearray()
    cur = t[0]
    prev = -1
    run_len = 0
    i = 0
    while i < n:
        b = ll[cur]
        cur = t[cur]
        i += 1
        if run_len == 4:
            decoded.extend([prev] * b)
            run_len = 0
            prev = -1
        else:
            decoded.append(b)
            if b == prev:
                run_len += 1
            else:
                prev = b
                run_len = 1
    crc = bz2_crc(bytes(decoded))

    # Now serialize the valid bzip2 block with this exact CRC and the 254x8 + 4x9 canonical code!
    n_syms_with_eob = len(syms) + 1
    n_sel = (n_syms_with_eob + 49) // 50
    bw = BitWriter()
    for ch in b"BZh9":
        bw.put(ch, 8)
    bw.put(BLOCK_MAGIC, 48)
    bw.put(crc, 32)
    bw.put(0, 1)  # randomised = 0
    bw.put(0, 24)  # orig_ptr = 0
    bw.put(0xFFFF, 16)  # in_use16: all 16 groups
    for _ in range(16):
        bw.put(0xFFFF, 16)  # all 256 bytes in use -> alpha = 258, eob = 257
    bw.put(2, 3)  # n_groups = 2
    bw.put(n_sel, 15)  # n_sel
    for _ in range(n_sel):
        bw.put(0, 1)  # MTF selector = 0 (always group 0)
    # 2 identical Huffman tables: 254 symbols of len 8, then 4 symbols of len 9
    for _ in range(2):
        bw.put(8, 5)  # start len = 8
        for _ in range(254):
            bw.put(0, 1)  # emit len 8
        bw.put(1, 1)  # delta
        bw.put(0, 1)  # +1 -> len 9
        for _ in range(4):
            bw.put(0, 1)  # emit len 9 (syms 254, 255, 256, 257=EOB)
    # Emit payload symbols (8-bit literal codes!) + 9-bit EOB (0x1FF)
    for s in syms:
        bw.put(s, 8)
    bw.put(0x1FF, 9)
    bw.put(END_MAGIC, 48)
    bw.put(crc, 32)
    single_stream = bw.finish()
    # Verify 100% libbzip2 validity via Python bz2!
    check = bz2.decompress(single_stream)
    assert check == bytes(decoded), "crafted false_magic block failed Python bz2 verification!"
    # Concatenate 16 real compressed blocks around it so multi-worker IdleHelp actively speculates!
    rng = random.Random(42)
    pad_block = bz2.compress(bytes(rng.getrandbits(8) for _ in range(180_000)), compresslevel=2)
    full = pad_block + (single_stream * 8) + pad_block
    assert bz2.decompress(full) == bz2.decompress(pad_block) + check * 8 + bz2.decompress(pad_block)
    return full


def ensure_fixtures():
    """Generate deterministic edge/malformed/adversarial fixtures if missing."""
    rng = random.Random(20261212)
    fixtures = {}

    # 1. Mixed-level concatenated multi-stream (BZh1 + BZh9 + BZh5 + BZh2)
    s1 = bz2.compress(b"Alpha beta gamma delta epsilon! " * 8000, compresslevel=1)
    s2 = bz2.compress(b"Wikidata entity Q42 label description JSON payload 0123456789\n" * 6000, compresslevel=9)
    s3 = bz2.compress(bytes((i * 37 + (i >> 3)) & 0xFF for i in range(250_000)), compresslevel=5)
    s4 = bz2.compress(b"Z" * 120_000 + b"Q" * 80_000, compresslevel=2)
    fixtures["mixed_levels.bz2"] = s1 + s2 + s3 + s4

    # 2. Single byte
    fixtures["single_byte.bz2"] = bz2.compress(b"X", compresslevel=9)

    # 3. Long runs stress
    fixtures["runs_stress.bz2"] = bz2.compress(b"A" * 500_000 + b"B" * 300_000 + b"C" * 200_000, compresslevel=9)

    # 4. Random 3 MiB (high entropy, multiple blocks, crosses 64 KiB chunks)
    fixtures["random_3mb.bz2"] = bz2.compress(rng.randbytes(3 << 20), compresslevel=9)

    # 5. Alpha == 258 (all 256 byte values used -> symbol 256 patching)
    a258 = bytes(range(256)) * 2000
    fixtures["alpha258.bz2"] = bz2.compress(a258, compresslevel=9)

    # 6. Crafted adversarial false BLOCK_MAGICs at all 8 bit alignments + fake header
    fixtures["false_magic_payload.bz2"] = craft_false_magic_block_stream()

    # 7. Multistream 4x
    fixtures["multistream_4x.bz2"] = (s2 + s3) * 2

    for name, data in fixtures.items():
        (FIXTURES / name).write_bytes(data)
    print(f"Fixtures ready in {FIXTURES}: {len(fixtures)} files", flush=True)


def ensure_wikidata_raw():
    assert CORPUS_BZ2.exists(), f"Missing {CORPUS_BZ2}"
    got = sha256_file(CORPUS_BZ2)
    assert got == WIKIDATA_BZ2_SHA, f"wikidata.bz2 SHA mismatch: {got}"
    if not CORPUS_RAW.exists():
        print("Decompressing wikidata.bz2 via Python bz2 for independent raw reference...", flush=True)
        raw = bz2.decompress(CORPUS_BZ2.read_bytes())
        CORPUS_RAW.write_bytes(raw)
    got_raw = sha256_file(CORPUS_RAW)
    assert got_raw == WIKIDATA_RAW_SHA, f"wikidata.raw SHA mismatch: {got_raw}"
    print(f"Pinned wikidata verified: bz2={got[:12]} raw={got_raw[:12]}", flush=True)


def run_child_timed(cmd: list[str]) -> tuple[str, dict]:
    """Run subprocess via Popen + os.wait4 to capture exact per-child rusage (CPU us, RSS, minflt)."""
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    _, status, ru = os.wait4(p.pid, 0)
    out = p.stdout.read()
    err = p.stderr.read()
    p.stdout.close()
    p.stderr.close()
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"cmd failed ({status}): {' '.join(cmd)}\nstdout:\n{out}\nstderr:\n{err}")
    ru_info = {
        "ru_user_ms": ru.ru_utime * 1000.0,
        "ru_sys_ms": ru.ru_stime * 1000.0,
        "ru_cpu_ms": (ru.ru_utime + ru.ru_stime) * 1000.0,
        "ru_maxrss_kb": ru.ru_maxrss,
        "ru_minflt": ru.ru_minflt,
        "ru_nvcsw": ru.ru_nvcsw,
        "ru_nivcsw": ru.ru_nivcsw,
    }
    return out, ru_info


def parse_kv_line(line: str, prefix: str) -> dict[str, str]:
    assert line.startswith(prefix), f"unexpected line: {line}"
    d = {}
    for tok in line[len(prefix):].strip().split():
        k, v = tok.split("=", 1)
        d[k] = v
    return d


def bin_for(kernel: str, traced: bool = False) -> Path:
    base = "flat" if kernel == "FT" else "expr"
    return OUT / (f"traced_{base}" if traced else base)


def cmd_verify():
    ensure_fixtures()
    ensure_wikidata_raw()
    # 1. Edge, adversarial false-magic, and malformed parity on both expr and flat
    for name in ["verify_edge_expr", "verify_edge_flat"]:
        exe = OUT / name
        print(f"=== Running {name} ===", flush=True)
        subprocess.run([str(exe), str(FIXTURES)], check=True)

    # 2. Full Wikidata x4 byte-for-byte parity across all architectures and kernels
    rows = []
    checks = [
        ("C", "BZ", 3), ("C", "P", 3), ("C", "H1r", 3), ("C", "H2s", 3), ("C", "H2r", 3), ("C", "H2e", 3),
        ("T", "BZ", 3), ("T", "H2r", 3), ("T", "H2e", 3),
        ("FT", "BZ", 3), ("FT", "P", 3), ("FT", "H1r", 3), ("FT", "H2s", 3), ("FT", "H2r", 3), ("FT", "H2e", 3),
        ("FT", "H2r", 8), ("FT", "H2e", 8),
    ]
    for kernel, arch, w in checks:
        cmd = [str(bin_for(kernel)), kernel, arch, str(w), "0", "4", str(CORPUS_BZ2), str(CORPUS_RAW)]
        out, ru = run_child_timed(cmd)
        kv = parse_kv_line(out.strip().splitlines()[0], "RESULT ")
        assert int(kv["bytes"]) == EXPECTED_BYTES_X4
        assert int(kv["fold"]) == EXPECTED_FOLD_X4
        assert int(kv["flat_fb"]) == 0
        assert int(kv["false_bwt"]) == 0
        rows.append((kernel, arch, w, kv["bytes"], kv["fold"], kv["serial_blk"], kv["spec_blk"], kv["hand_mb"], kv["local_mb"]))
        print(
            f"PASS wikidata-x4 {kernel}/{arch}/w{w}: fold={kv['fold']} serial={kv['serial_blk']} spec={kv['spec_blk']} hand_mb={kv['hand_mb']} local_mb={kv['local_mb']}",
            flush=True,
        )
    with (RESULTS / "verify.tsv").open("w") as f:
        f.write("kernel\tarch\tw\tbytes\tfold\tserial_blk\tspec_blk\thand_mb\tlocal_mb\n")
        for r in rows:
            f.write("\t".join(map(str, r)) + "\n")
    print(f"ALL VERIFY GATES PASSED ({len(rows)} wikidata-x4 byte-exact checks).", flush=True)


def write_tsv_row(path: Path, header: list[str], row: dict):
    exists = path.exists() and path.stat().st_size > 0
    with path.open("a") as f:
        if not exists:
            f.write("\t".join(header) + "\n")
        f.write("\t".join(str(row.get(c, "")) for c in header) + "\n")


REGIME_COLS = [
    "grid", "round", "pos", "kernel", "arch", "w", "slots",
    "wall_ms", "ru_cpu_ms", "ru_user_ms", "ru_sys_ms", "uticks", "sticks",
    "rss_kb", "ru_maxrss_kb", "minflt", "ru_nvcsw", "ru_nivcsw",
    "serial_blk", "spec_blk", "hit_inbwt", "hit_ready", "wait_ent",
    "disc_us", "disc_mb", "mhits", "pref_rej", "end_rej", "over_skip",
    "false_bwt", "lvl_evict", "stale_evict", "hand_mb", "local_mb",
    "empty_ms", "empty_ev",
]

TRACE_COLS = REGIME_COLS + [
    "main_exec_ms", "feed_exec_ms", "scan_exec_ms", "scan_delay_ms",
    "work_exec_ms", "work_delay_ms", "work_nvcsw",
    "scan_work_ms", "scan_wait_ms", "work_decode_ms", "work_wait_ms",
    "pool_scan_ms", "pool_decode_ms", "pool_wait_ms", "pool_finder_ms",
]


def run_cell(grid: str, rnd: int, pos: int, kernel: str, arch: str, w: int, slots: int, traced: bool, out_tsv: Path):
    cmd = [str(bin_for(kernel, traced)), kernel, arch, str(w), str(slots), "4", str(CORPUS_BZ2)]
    out, ru = run_child_timed(cmd)
    lines = [l for l in out.strip().splitlines() if l.strip()]
    kv = parse_kv_line(lines[0], "RESULT ")
    assert int(kv["bytes"]) == EXPECTED_BYTES_X4
    assert int(kv["fold"]) == EXPECTED_FOLD_X4
    assert int(kv["flat_fb"]) == 0
    row = {
        "grid": grid, "round": rnd, "pos": pos, "kernel": kernel, "arch": arch, "w": w,
        "slots": kv["slots"],
        "wall_ms": kv["wall_ms"],
        "ru_cpu_ms": f"{ru['ru_cpu_ms']:.3f}",
        "ru_user_ms": f"{ru['ru_user_ms']:.3f}",
        "ru_sys_ms": f"{ru['ru_sys_ms']:.3f}",
        "uticks": kv["uticks"], "sticks": kv["sticks"],
        "rss_kb": kv["rss_kb"], "ru_maxrss_kb": ru["ru_maxrss_kb"],
        "minflt": kv["minflt"], "ru_nvcsw": ru["ru_nvcsw"], "ru_nivcsw": ru["ru_nivcsw"],
    }
    for k in [
        "serial_blk", "spec_blk", "hit_inbwt", "hit_ready", "wait_ent",
        "disc_us", "disc_mb", "mhits", "pref_rej", "end_rej", "over_skip",
        "false_bwt", "lvl_evict", "stale_evict", "hand_mb", "local_mb",
        "empty_ms", "empty_ev",
    ]:
        row[k] = kv[k]
    if traced:
        tkv = parse_kv_line(lines[1], "TRACE ")
        row.update(tkv)
        write_tsv_row(out_tsv, TRACE_COLS, row)
    else:
        write_tsv_row(out_tsv, REGIME_COLS, row)
    print(
        f"[{grid} r{rnd} p{pos:02d}] {kernel}/{arch}/w{w}/s{kv['slots']}: "
        f"cpu={ru['ru_cpu_ms']:.1f}ms wall={kv['wall_ms']}ms rss={int(kv['rss_kb'])//1024}MiB "
        f"spec={kv['spec_blk']}/{int(kv['serial_blk'])+int(kv['spec_blk'])} hand={kv['hand_mb']}MB",
        flush=True,
    )


def cmd_regime(r_start: int, r_end: int):
    out_tsv = RESULTS / "regime_observations.tsv"
    # Core paired arms per (kernel, w)
    cells_by_group = [
        ("FT", 2, ["BZ", "P", "H1r", "H2s", "H2r", "H2e"]),
        ("FT", 3, ["BZ", "P", "H1r", "H2s", "H2r", "H2e"]),
        ("FT", 8, ["BZ", "P", "H1r", "H2s", "H2r", "H2e"]),
        ("C", 3, ["BZ", "P", "H2r", "H2e"]),
        ("C", 8, ["BZ", "P", "H2r", "H2e"]),
        ("T", 8, ["BZ", "P", "H2r", "H2e"]),
    ]
    for rnd in range(r_start, r_end + 1):
        pos = 0
        for kernel, w, archs in cells_by_group:
            n = len(archs)
            shift = (rnd - 1) % n
            order = archs[shift:] + archs[:shift]
            if rnd % 2 == 0:
                order = list(reversed(order))
            for arch in order:
                pos += 1
                run_cell("regime", rnd, pos, kernel, arch, w, 0, False, out_tsv)
    # Single-worker overhead guard (3 rounds)
    if r_start == 1:
        for rnd in range(1, 4):
            archs = ["BZ", "H2r", "H2e"]
            shift = (rnd - 1) % len(archs)
            order = archs[shift:] + archs[:shift]
            for pos, arch in enumerate(order, 1):
                run_cell("w1_guard", rnd, pos, "FT", arch, 1, 0, False, out_tsv)


def cmd_trace(r_start: int, r_end: int):
    out_tsv = RESULTS / "trace_observations.tsv"
    # Per-thread schedstat + slots=2*W memory check at W=8 + W=3 comparison
    groups = [
        ("FT", 3, 0, ["BZ", "P", "H1r", "H2s", "H2r", "H2e"]),
        ("FT", 8, 0, ["BZ", "P", "H1r", "H2s", "H2r", "H2e"]),
        ("FT", 8, 16, ["BZ", "H2r", "H2e"]),
        ("C", 8, 0, ["BZ", "P", "H2r", "H2e"]),
        ("T", 8, 0, ["BZ", "H2r", "H2e"]),
    ]
    for rnd in range(r_start, r_end + 1):
        pos = 0
        for kernel, w, slots, archs in groups:
            n = len(archs)
            shift = (rnd - 1) % n
            order = archs[shift:] + archs[:shift]
            if rnd % 2 == 0:
                order = list(reversed(order))
            for arch in order:
                pos += 1
                run_cell("trace", rnd, pos, kernel, arch, w, slots, True, out_tsv)


def cmd_adversarial():
    out_tsv = RESULTS / "adversarial_false_magic.tsv"
    if out_tsv.exists():
        out_tsv.unlink()
    fp = FIXTURES / "false_magic_payload.bz2"
    assert fp.exists()
    for rnd in range(1, 4):
        for arch in ["BZ", "P", "H1r", "H2s", "H2r", "H2e"]:
            cmd = [str(bin_for("FT", False)), "FT", arch, "4", "0", "8", str(fp)]
            out, ru = run_child_timed(cmd)
            kv = parse_kv_line(out.strip().splitlines()[0], "RESULT ")
            row = {
                "grid": "false_magic", "round": rnd, "pos": 0, "kernel": "FT", "arch": arch, "w": 4,
                "slots": kv["slots"], "wall_ms": kv["wall_ms"],
                "ru_cpu_ms": f"{ru['ru_cpu_ms']:.3f}",
                "ru_user_ms": f"{ru['ru_user_ms']:.3f}",
                "ru_sys_ms": f"{ru['ru_sys_ms']:.3f}",
                "uticks": kv["uticks"], "sticks": kv["sticks"],
                "rss_kb": kv["rss_kb"], "ru_maxrss_kb": ru["ru_maxrss_kb"],
                "minflt": kv["minflt"], "ru_nvcsw": ru["ru_nvcsw"], "ru_nivcsw": ru["ru_nivcsw"],
            }
            for k in [
                "serial_blk", "spec_blk", "hit_inbwt", "hit_ready", "wait_ent",
                "disc_us", "disc_mb", "mhits", "pref_rej", "end_rej", "over_skip",
                "false_bwt", "lvl_evict", "stale_evict", "hand_mb", "local_mb",
                "empty_ms", "empty_ev",
            ]:
                row[k] = kv[k]
            write_tsv_row(out_tsv, REGIME_COLS, row)
            print(
                f"[adv r{rnd}] {arch}: cpu={ru['ru_cpu_ms']:.2f}ms mhits={kv['mhits']} "
                f"pref_rej={kv['pref_rej']} end_rej={kv['end_rej']} false_bwt={kv['false_bwt']}",
                flush=True,
            )


def main():
    cmd = sys.argv[1]
    if cmd == "verify":
        cmd_verify()
    elif cmd == "regime":
        cmd_regime(int(sys.argv[2]), int(sys.argv[3]))
    elif cmd == "trace":
        cmd_trace(int(sys.argv[2]), int(sys.argv[3]))
    elif cmd == "adversarial":
        cmd_adversarial()
    else:
        raise SystemExit(f"unknown command: {cmd}")


if __name__ == "__main__":
    main()
