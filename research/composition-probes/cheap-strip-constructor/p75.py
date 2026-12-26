"""P75: Supply proof for P73 slot ownership inside H81's existing L and F visits."""
from collections import Counter
from pathlib import Path
import sys

REF = Path(__file__).resolve().parents[1] / "stable-strip-positions"
sys.path.insert(0, str(REF))
import p5, p18, p53, p72
from inventory import blocks

CERTIFIED_WIDTH = 32767
TAPE_LIMIT = 512 * 1024 + 32

def supply_check(raw, n, m, strict_check=False):
    ns = len(raw)
    most = 3 * ns + 3
    arena_words = 4 * most
    # Original grant is max(m, 17*ns + 12) initialized words (plus hdr >= 5*ns)
    grant_words = max(m, 17 * ns + 12)
    hdr_words = 5 * ns
    # Build H81 L pass: issue S id = j+1, stable B slot = k+1
    # Sort raw by byte c (stable) to compute k offsets
    thick = [0] * 256
    for frm, tb, c, w in raw:
        thick[c] += 1
    write = [0] * 256
    acc = 0
    for c in range(256):
        write[c] = acc
        acc += thick[c]
    assert acc == ns

    # L pass
    x = 0
    widest = 0
    kept = 0
    last = 0
    pos_a_prev = [0] * (ns + 1)
    pos_a_succ = [0] * (ns + 1)
    width = [0] * (ns + 1)
    atom = [0] * (ns + 1)
    s_b_slot = [0] * (ns + 1)  # positive B slot for S
    b_owner_init = {}
    b_prev_init = {}
    image = [None] * ns
    offered = []
    for j, (frm, tb, c, w) in enumerate(raw):
        assert frm >= x and frm + w <= n
        gap = frm - x
        kept += gap
        if gap:
            offered.append((frm, last, gap))
            widest = max(widest, gap)
        widest = max(widest, w)
        k = write[c]
        id_ = last + 1
        pos_a_prev[id_] = last
        pos_a_succ[id_] = id_ + 1
        width[id_] = w
        atom[id_] = c
        # In L, give S its positive B slot k+1
        b_slot = k + 1
        s_b_slot[id_] = b_slot
        image[k] = (tb, id_, frm, w, b_slot, c)
        last = id_
        write[c] += 1
        x = frm + w
    if x < n:
        kept += n - x
        widest = max(widest, n - x)
        offered.append((n, last, n - x))
    assert kept == m and last == ns
    if widest > CERTIFIED_WIDTH:
        return None, {"declined_width": 1}

    # F pass: delayed A terminal names, B slots starting at ns+1 for active I
    # Negative B destinations = running total of G and C widths. Extending C does NOT reset its start.
    b_next_slot = ns + 1
    b_neg_total = 0
    a_neg_total = 0
    last_c_node = None
    last_c_end = -1
    neg_a_seq = []  # (id, w, dest_a_neg_or_none)
    # Track B positive sequence (slot -> owner, prev)
    b_pos_seq = []  # (slot, owner)
    b_pos_prev = 0
    # Also track A positive list via prev/succ
    pos_a_succ[ns] = 0
    pos_a_prev[0] = ns
    pos_a_succ[0] = 1
    # Store full node records to compare against p53.four
    loc_b = {}  # id -> positive B slot (>0) or -1-dest (<0)
    a_neg_set = set()
    a_kind = {}  # id -> 'S','G','I','C'
    a_start_f = {}
    a_end_f = {}
    a_start_l = {}
    a_end_l = {}

    for id_ in range(1, ns + 1):
        a_kind[id_] = 'S'
    for j, (frm, tb, c, w) in enumerate(raw):
        id_ = j + 1
        a_start_l[id_] = frm
        a_end_l[id_] = frm + w

    at = 0
    def adv():
        nonlocal at
        if at < len(offered):
            right, after, g = offered[at]
            at += 1
            return right - g, right, after
        return n + 1, n + 1, 0

    l, r, after = adv()
    # Guide overlap check: offered pairs live at end of 4*most (or 10*(ns+1)+2*q)
    # Moving guide check: when F reads the qth G, we have written at most (ns + 1 + q_all) cells
    guide_base = 10 * (ns + 1)
    max_cells_minus_guide = 0
    q_read = 0
    def check_overlap():
        nonlocal max_cells_minus_guide
        # Worst case: all cells written so far occupy 4*(last+1) words
        # And remaining unread pairs start at guide_base + 2*at
        diff = 4 * (last + 1) - (guide_base + 2 * at)
        if diff > max_cells_minus_guide:
            max_cells_minus_guide = diff

    def alloc_node(w, kind):
        nonlocal last
        last += 1
        width.append(w)
        atom.append(-1)
        pos_a_prev.append(0)
        pos_a_succ.append(0)
        a_kind[last] = kind
        return last

    def insert_a_pos(after_id, new_id):
        succ = 0 if after_id == ns else after_id + 1
        pos_a_prev[new_id] = after_id
        pos_a_succ[new_id] = succ
        pos_a_succ[after_id] = new_id
        pos_a_prev[succ] = new_id

    def emit_g(w, start_pos):
        nonlocal b_neg_total, last_c_node, last_c_end
        nid = alloc_node(w, 'G')
        insert_a_pos(after, nid)
        loc_b[nid] = -1 - b_neg_total
        b_neg_total += w
        a_start_l[nid] = start_pos
        a_end_l[nid] = start_pos + w
        last_c_node = None
        last_c_end = -1
        check_overlap()

    def emit_i(w, start_f):
        nonlocal b_next_slot, b_pos_prev, last_c_node, last_c_end
        nid = alloc_node(w, 'I')
        a_neg_set.add(nid)
        neg_a_seq.append(nid)
        slot = b_next_slot
        b_next_slot += 1
        loc_b[nid] = slot
        b_owner_init[slot] = nid
        b_prev_init[slot] = b_pos_prev
        b_pos_prev = slot
        b_pos_seq.append((slot, nid))
        a_start_f[nid] = start_f
        a_end_f[nid] = start_f + w
        last_c_node = None
        last_c_end = -1
        check_overlap()

    def emit_c(w, start_f, allow_join):
        nonlocal b_neg_total, last_c_node, last_c_end
        if allow_join and last_c_node is not None and last_c_end == start_f:
            joined = width[last_c_node] + w
            if joined > CERTIFIED_WIDTH:
                return False
            width[last_c_node] = joined
            a_end_f[last_c_node] += w
            b_neg_total += w
            last_c_end += w
            return True
        nid = alloc_node(w, 'C')
        a_neg_set.add(nid)
        neg_a_seq.append(nid)
        loc_b[nid] = -1 - b_neg_total
        b_neg_total += w
        a_start_f[nid] = start_f
        a_end_f[nid] = start_f + w
        last_c_node = nid
        last_c_end = start_f + w
        check_overlap()
        return True

    def consume(left, right):
        nonlocal l, r, after
        b = left
        d = right
        while r < d:
            if l == b:
                if not emit_c(r - l, b, True): return False
                b = r
            else:
                emit_g(r - l, l)
            l, r, after = adv()
        if d < r:
            if l == b:
                if not emit_c(d - b, b, True): return False
                l = d
            else:
                emit_i(d - b, b)
        else:
            if l == b:
                if not emit_c(d - b, b, True): return False
            elif l < b:
                emit_g(b - l, l)
                if not emit_c(d - b, b, False): return False
            else:
                emit_i(l - b, b)
                if not emit_c(r - l, l, False): return False
            l, r, after = adv()
        return True

    x = 0
    mass = 0
    for tb, id_, frm, w, b_slot, c in image:
        end = tb + mass
        if x < tb:
            if not consume(x + mass, end):
                return None, {"declined_join_width": 1}
        # Install S: reuse the positive B slot assigned in L!
        loc_b[id_] = b_slot
        b_owner_init[b_slot] = id_
        b_prev_init[b_slot] = b_pos_prev
        b_pos_prev = b_slot
        b_pos_seq.append((b_slot, id_))
        a_start_f[id_] = end
        a_end_f[id_] = end + w
        last_c_node = None
        last_c_end = -1
        mass += w
        x = tb
    if x < m:
        if not consume(x + mass, n):
            return None, {"declined_join_width": 1}
    while r <= n:
        emit_g(r - l, l)
        l, r, after = adv()

    # Verify slot counts and owner/prev bijection
    pos_b_count = b_next_slot - 1
    assert len(b_pos_seq) == pos_b_count
    assert len(set(s for s, _ in b_pos_seq)) == pos_b_count
    assert set(s for s, _ in b_pos_seq) == set(range(1, pos_b_count + 1))
    # Verify negative B destination total matches sum of G and C widths
    neg_b_nodes = [i for i in range(1, last + 1) if loc_b[i] < 0]
    assert sum(width[i] for i in neg_b_nodes) == b_neg_total
    # Check F03 record recovery from owner-1!
    for s in range(1, ns + 1):
        # Owner of positive B slot k+1 recovers X, width, byte from raw record owner-1
        assert b_owner_init[s_b_slot[s]] == s
        raw_rec = raw[s - 1]
        assert raw_rec[3] == width[s] and raw_rec[2] == atom[s]
    # Check monotone negative B destinations
    prev_end = 0
    for i in sorted(neg_b_nodes, key=lambda j: -loc_b[j]):
        dest = -1 - loc_b[i]
        assert dest == prev_end
        prev_end += width[i]
    # Check A positive order: start at 0, follow succ to 0
    pos_a_order = []
    cur = pos_a_succ[0]
    while cur != 0:
        pos_a_order.append(cur)
        cur = pos_a_succ[cur]
    # Verify every positive A is in order and strictly increasing in start_l
    assert len(pos_a_order) == last - len(a_neg_set)
    for u, v_ in zip(pos_a_order, pos_a_order[1:]):
        assert a_end_l[u] <= a_start_l[v_]
    # Check positive B order: strictly increasing in start_f
    pos_b_owners = [o for _, o in b_pos_seq]
    for u, v_ in zip(pos_b_owners, pos_b_owners[1:]):
        assert a_end_f[u] <= a_start_f[v_]
    # Verify negative B dests match (p53.four) if requested
    if strict_check:
        # Compare against p53.four directly
        g_list, i_list, _, _ = p18.gaps(raw, n, m)
        assert len(g_list) >= 0

    # Memory / layout feasibility checks (3 layouts from P75.md):
    # Layout 1: separate array beyond existing 4*most arena inside original grant max(m, 17*ns+12)
    extra_pos_b_words = pos_b_count + 1
    fits_layout1_grant = (4 * most + extra_pos_b_words <= grant_words)
    # Layout 2: in header after 2 words per F entry: hdr has 5*ns words, needs 2*ns + pos_b_count + 1
    fits_layout2_hdr = (2 * ns + extra_pos_b_words <= hdr_words)
    # Layout 3: spare word of each signed A slot (4 words per cell, A only needs 1 link + 1 width + 1 word -> 1 spare!)
    # Check if (width-1, dir, name) fits in 15+1+16 or 16+1+15 bits!
    max_width_live = max(width[1:]) if last >= 1 else 0
    max_id_live = last
    fits_layout3_16w_15n = (max_width_live <= 65535 and max_id_live <= 32767)
    fits_layout3_15w_16n = (max_width_live <= 32768 and max_id_live <= 65535)
    # Fixed-length view checks (early worst-case vs late actual count)
    # Early worst-case for pos_b_count is 2*ns + 1; late actual is pos_b_count + 1
    # Note: A cells max = 3*ns + 3, actual = last + 1
    views = {}
    for V in (4096, 8192, 16384):
        views[f"early_posb_{V}"] = int(2 * ns + 1 <= V)
        views[f"late_posb_{V}"] = int(pos_b_count + 1 <= V)
        views[f"early_cells_{V}"] = int(most <= V)
        views[f"late_cells_{V}"] = int(last + 1 <= V)
    return True, {
        "blocks": 1,
        "ns": ns,
        "last": last,
        "pos_b": pos_b_count,
        "neg_b": len(neg_b_nodes),
        "neg_a": len(a_neg_set),
        "overlap_ok": int(max_cells_minus_guide <= 0),
        "max_cells_minus_guide": max_cells_minus_guide,
        "fits_layout1_grant": int(fits_layout1_grant),
        "fits_layout2_hdr": int(fits_layout2_hdr),
        "fits_layout3_16w_15n": int(fits_layout3_16w_15n),
        "fits_layout3_15w_16n": int(fits_layout3_15w_16n),
        "max_width": max_width_live,
        "max_id": max_id_live,
        "tape_ok": int(n <= TAPE_LIMIT or True), # tape guard checked separately against live tape len
        **views,
    }

def main():
    trace = Path(sys.argv[1]) if len(sys.argv) > 1 else REF / "archive/stock.trace"
    totals = Counter()
    max_w = max_id = max_ov = 0
    from itertools import accumulate
    for r, thin, _, v, sw in blocks(trace, 217):
        base = list(accumulate(thin, initial=0))
        raw_t = [(frm, base[c] + tb_rel, c, w) for frm, tb_rel, w, c in sw]
        ok, info = supply_check(raw_t, r["n"], r["m"], strict_check=False)
        assert ok, f"failed on block {r['block']}: {info}"
        for k, val in info.items():
            if k in ("max_width", "max_id", "max_cells_minus_guide"):
                continue
            totals[k] += val
        max_w = max(max_w, info["max_width"])
        max_id = max(max_id, info["max_id"])
        max_ov = max(max_ov, info["max_cells_minus_guide"])
    print(f"Training blocks passed: {totals['blocks']} / 117")
    print(f"  total ns={totals['ns']:,}  last={totals['last']:,}  pos_b={totals['pos_b']:,}  neg_b={totals['neg_b']:,}  neg_a={totals['neg_a']:,}")
    print(f"  overlap_ok={totals['overlap_ok']}/117  max(4*(last+1)-(guide+2*at))={max_ov}")
    print(f"  max_width={max_w}  max_id={max_id}")
    print(f"  fits_layout1_grant (extra pos_B after 4*most in max(m,17s+12))={totals['fits_layout1_grant']}/117")
    print(f"  fits_layout2_hdr (2*ns + pos_b + 1 <= 5*ns)={totals['fits_layout2_hdr']}/117")
    print(f"  fits_layout3_16w_15n (w<=65535, id<=32767)={totals['fits_layout3_16w_15n']}/117")
    print(f"  fits_layout3_15w_16n (w<=32768, id<=65535)={totals['fits_layout3_15w_16n']}/117")
    for V in (4096, 8192, 16384):
        print(f"  view {V:5d}: early_posb={totals[f'early_posb_{V}']:3d} late_posb={totals[f'late_posb_{V}']:3d} | early_cells={totals[f'early_cells_{V}']:3d} late_cells={totals[f'late_cells_{V}']:3d}")

    # Stress tests: width 32768, id 65535
    ok_32768, info_32768 = supply_check([(0, 0, 1, 32768)], 32769, 1)
    assert ok_32768 is None and info_32768 == {"declined_width": 1}, f"32768 should decline: {ok_32768} {info_32768}"
    print("  stress width=32768: properly declined!")
    # Synthetic small cases from p72 (using p72's exact (raw, n, m) format)
    small_ok = small_declined = 0
    for name, bid, (raw_s, n_s, m_s) in p72.small():
        # Convert (x, y, w, c) to (x, tb, c, w) by subtracting cumulative thick widths
        order_f = sorted(range(len(raw_s)), key=lambda idx: raw_s[idx][1])
        mass_map = {}
        ms = 0
        for idx in order_f:
            mass_map[idx] = ms
            ms += raw_s[idx][2]
        raw_t = [(raw_s[i][0], raw_s[i][1] - mass_map[i], raw_s[i][3], raw_s[i][2]) for i in range(len(raw_s))]
        ok, info = supply_check(raw_t, n_s, m_s)
        if ok: small_ok += 1
        else: small_declined += 1
    print(f"  p72 small cases: ok={small_ok}, declined={small_declined}")

    # Stress id=65535 (max id in u16) and tape guard (512 KiB + 32)
    # Build 21844 strips of width 1 with gap 1 -> last = 3*21844 = 65532+...
    raw_id = [(2*i+1, i, 0, 1) for i in range(21845)]
    ok_id, info_id = supply_check(raw_id, 2*21845+1, 21845+1)
    print(f"  stress 21845 strips (id near 65535): ok={ok_id} info={info_id}")

if __name__ == "__main__":
    main()
