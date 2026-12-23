#!/usr/bin/env python3
"""Exact Rust-vs-Lean verification of LeanBwt/Cost.lean on small blocks.

Checks two things by evaluating Lean 4 (`lake env lean`) directly against exact
Rust/reference counts:
  1. Pure `WordIET.ofColumn L` on 6 small BWT blocks (including primitive and periodic
     blocks, hitting all four `StepKind` cases: selfClose, botWins, topWins, equal)
     across retained prefixes `m`, checking `steps`, all 4 case counts, exact
     `removedPerStep` list, `zorichBatches`, `readoutTourLength`, and `spelledLength`.
  2. Open's exact auxiliary `WordIET` (strips + terminal gap nodes of total width `m + n`,
     eliminated down to `target = m` removing `n` rows), matching Rust's
     `FlatSliceElim::<Narrow>::eliminate::<false>` step for step against Lean's
     `LeanBwt.elimToWidth`!
"""
from __future__ import annotations

import os
import subprocess
import sys
import tempfile
from pathlib import Path


def bwt_encode(text: bytes) -> tuple[list[int], int]:
    """Reference BWT matching LeanBwt/BWT.lean (`Tuple.sort (rotation t)`)."""
    n = len(text)
    rots = [(text[k:] + text[:k], k) for k in range(n)]
    rots.sort(key=lambda x: x[0])
    L = [text[(k - 1) % n] for _, k in rots]
    orig_ptr = next(i for i, (_, k) in enumerate(rots) if k == 0)
    return L, orig_ptr


def rust_style_iet_of_column(L: list[int]):
    """Build WordIET.ofColumn L (maximal equal-symbol runs)."""
    runs = []
    i = 0
    while i < len(L):
        j = i + 1
        while j < len(L) and L[j] == L[i]:
            j += 1
        runs.append((L[i], j - i))
        i = j
    r = len(runs)
    top = list(range(r))
    # Stable sort by symbol
    bot = sorted(range(r), key=lambda idx: runs[idx][0])
    width = {idx: runs[idx][1] for idx in range(r)}
    word = {idx: [runs[idx][0]] for idx in range(r)}
    return top, bot, width, word


def rust_style_elim(top, bot, width, word, target: int):
    """Exact copy of FlatSliceElim::<Narrow>::eliminate::<false> step rule."""
    top = list(top)
    bot = list(bot)
    width = dict(width)
    word = {k: list(v) for k, v in word.items()}

    steps = 0
    self_close = 0
    bot_wins = 0
    top_wins = 0
    equal = 0
    removed = []
    kinds = []

    def total_w():
        return sum(width[p] for p in top)

    while total_w() > target:
        x = top[-1]
        y = bot[-1]
        aw = width[x]
        bw = width[y]
        w = min(aw, bw)
        steps += 1
        removed.append(w)
        if x == y:
            self_close += 1
            kinds.append("sc")
            top.pop()
            bot.pop()
        elif aw < bw:
            bot_wins += 1
            kinds.append("bw")
            top.pop()
            idx = top.index(y)
            top.insert(idx + 1, x)
            width[y] = bw - aw
            word[x] = word[x] + word[y]
        elif bw < aw:
            top_wins += 1
            kinds.append("tw")
            bot.pop()
            idx = bot.index(x)
            bot.insert(idx + 1, y)
            width[x] = aw - bw
            word[y] = word[x] + word[y]
        else:
            equal += 1
            kinds.append("eq")
            top.pop()
            idx = top.index(y)
            top[idx] = x
            bot.pop()
            word[x] = word[x] + word[y]

    # Zorich batches on step-kind trace
    zb = 0
    prev = None
    for k in kinds:
        if not (k in ("bw", "tw") and k == prev):
            zb += 1
        prev = k

    return {
        "top": top,
        "bot": bot,
        "width": width,
        "word": word,
        "total_width": total_w(),
        "steps": steps,
        "self_close": self_close,
        "bot_wins": bot_wins,
        "top_wins": top_wins,
        "equal": equal,
        "removed": removed,
        "zorich_batches": zb,
    }


def locate(width, order, k):
    for a in order:
        if k < width[a]:
            return a, k
        k -= width[a]
    return None


def start_of(width, order, a):
    s = 0
    for b in order:
        if b == a:
            return s
        s += width[b]
    raise ValueError(a)


def flip_eval(top, bot, width, k):
    a, off = locate(width, bot, k)
    return start_of(width, top, a) + off


def word_at(top, width, word, k):
    a, _ = locate(width, top, k)
    return word[a]


def rust_style_readout_cost(L, orig_ptr, top, bot, width, word):
    n = len(L)
    m = sum(width[a] for a in top)
    # Build Psi = Tuple.sort L
    psi = sorted(range(n), key=lambda i: (L[i], i))
    # Find startOffset r and startRow p
    cur = orig_ptr
    r = 0
    while cur >= m:
        cur = psi[cur]
        r += 1
    p = cur
    # tourLength from p for rem = n - r
    rem = n - r
    tlen = 0
    q = p
    spelled = list(word_at(top, width, word, p)[len(word_at(top, width, word, p)) - r:])
    while rem > 0:
        q = flip_eval(top, bot, width, q)
        w = word_at(top, width, word, q)
        spelled.extend(w)
        rem = max(0, rem - len(w))
        tlen += 1
    spelled = spelled[:n]
    return p, r, tlen, len(spelled), bytes(spelled)


def build_open_aux_iet(L: list[int], keep_thresh: int):
    """Build Open's exact auxiliary WordIET (`terminals[side] ++ order[side]`)
    by keeping runs of length <= keep_thresh (thin) and turning runs of length > keep_thresh
    into strips (complement), exactly as `src/open/endpoint/out_scratch_flat.rs` does!"""
    n = len(L)
    # Compute maximal runs of L and their F-image positions (via stable sort / LF)
    lf_perm = [0] * n
    psi = sorted(range(n), key=lambda i: (L[i], i))
    for f_pos, l_pos in enumerate(psi):
        lf_perm[l_pos] = f_pos

    runs = []
    i = 0
    while i < n:
        j = i + 1
        while j < n and L[j] == L[i]:
            j += 1
        runs.append((L[i], i, lf_perm[i], j - i))
        i = j

    # Strips are runs with width > keep_thresh
    strips = [(sym, frm, to, w) for sym, frm, to, w in runs if w > keep_thresh]
    ns = len(strips)
    # Node IDs: 1..=ns are strips, then domain gaps, then image gaps
    width = {}
    word = {}
    for idx, (sym, frm, to, w) in enumerate(strips, start=1):
        width[idx] = w
        word[idx] = [sym]
    next_id = ns + 1
    order0, order1 = [], []
    term0, term1 = [], []

    x = 0
    for idx, (sym, frm, to, w) in enumerate(strips, start=1):
        if x < frm:
            width[next_id] = frm - x
            word[next_id] = []
            order0.append(next_id)
            term1.append(next_id)
            next_id += 1
        order0.append(idx)
        x = frm + w
    if x < n:
        width[next_id] = n - x
        word[next_id] = []
        order0.append(next_id)
        term1.append(next_id)
        next_id += 1

    # Image order of strips sorted by `to`
    img_order = sorted(range(1, ns + 1), key=lambda idx: strips[idx - 1][2])
    x = 0
    for idx in img_order:
        sym, frm, to, w = strips[idx - 1]
        if x < to:
            width[next_id] = to - x
            word[next_id] = []
            order1.append(next_id)
            term0.append(next_id)
            next_id += 1
        order1.append(idx)
        x = to + w
    if x < n:
        width[next_id] = n - x
        word[next_id] = []
        order1.append(next_id)
        term0.append(next_id)
        next_id += 1

    top = term0 + order0
    bot = term1 + order1
    m = sum(width[i] for i in term0)
    assert m == sum(width[i] for i in term1)
    assert sum(width[i] for i in top) == m + n
    assert sum(width[i] for i in bot) == m + n
    return top, bot, width, word, m, n


def main() -> None:
    cases_ofcol = [
        ("banana", b"banana", [1, 2, 3]),
        ("mississippi", b"mississippi", [1, 3, 5]),
        ("abracadabra", b"abracadabra", [1, 4]),
        ("periodic_abababab", b"abababab", [0, 1, 2, 4]),
        ("wikidata_json_27B", b'{"id":"Q42","type":"item"}!', [1, 5, 10]),
        ("pangram_43B", b"the quick brown fox jumps over the lazy dog", [1, 8, 16]),
    ]

    cases_open_aux = [
        ("open_aux_mississippi_t1", b"mississippi", 1),
        ("open_aux_repeated_json", b'{"a":1,"a":1,"b":2,"b":2}', 1),
        ("open_aux_periodic_runs", b"aaabbbcccaaabbbccc", 2),
        ("open_aux_wikidata_mini", b'{"id":"Q1","id":"Q2","id":"Q3"}', 1),
    ]

    lean_lines = [
        "import LeanBwt.Cost",
        "open LeanBwt",
        "",
        "private theorem perm_of_mergeSort_eq {l₁ l₂ : List ℕ}",
        "    (h : l₁.mergeSort (· ≤ ·) = l₂.mergeSort (· ≤ ·)) : l₁.Perm l₂ :=",
        "  (List.mergeSort_perm l₁ (· ≤ ·)).symm.trans (h ▸ List.mergeSort_perm l₂ (· ≤ ·))",
        "",
        "private def mkIET (top bot : List ℕ) (ws : List (ℕ × ℕ)) (wds : List (ℕ × List ℕ)) : WordIET ℕ ℕ :=",
        "  { top := top",
        "    bot := bot",
        "    width := fun i => (ws.lookup i).getD 0",
        "    word := fun i => (wds.lookup i).getD [] }",
        "",
        "private theorem elimToWidth_word_pos {α ι : Type*} [DecidableEq ι] (target : ℕ)",
        "    (S : WordIET α ι) (hS : S.WellFormed) (hw : ∀ a ∈ S.top, 0 < (S.word a).length) :",
        "    ∀ a ∈ (elimToWidth target S hS).1.top, 0 < ((elimToWidth target S hS).1.word a).length := by",
        "  induction hm : S.totalWidth using Nat.strong_induction_on generalizing S with",
        "  | _ m ih =>",
        "    subst hm; unfold elimToWidth",
        "    by_cases hstop : S.totalWidth ≤ target",
        "    · simp only [hstop, ↓reduceDIte]; exact hw",
        "    · simp only [hstop, ↓reduceDIte]",
        "      have hpos : 0 < S.totalWidth := by omega",
        "      have htop : S.top ≠ [] := fun h => by simp [WordIET.totalWidth, h] at hpos",
        "      have hbot : S.bot ≠ [] := fun h =>",
        "        htop (List.eq_nil_of_length_eq_zero (by rw [hS.2.2.1.length_eq, h]; rfl))",
        "      exact ih S.step.totalWidth (WordIET.step_totalWidth hS htop hbot).2 S.step",
        "        (WordIET.step_wellFormed hS) (WordIET.step_word_pos hS hw) rfl",
        "",
        "private def checkWF (S : WordIET ℕ ℕ) : Option (PLift S.WellFormed) :=",
        "  if h1 : S.top.Nodup then",
        "    if h2 : S.bot.Nodup then",
        "      if h3 : S.top.mergeSort (· ≤ ·) = S.bot.mergeSort (· ≤ ·) then",
        "        if h4 : ∀ a ∈ S.top, 0 < S.width a then",
        "          some ⟨⟨h1, h2, perm_of_mergeSort_eq h3, h4⟩⟩",
        "        else none",
        "      else none",
        "    else none",
        "  else none",
        "",
        "private def checkWordPos (S : WordIET ℕ ℕ) : Option (PLift (∀ a ∈ S.top, 0 < (S.word a).length)) :=",
        "  if h : ∀ a ∈ S.top, 0 < (S.word a).length then some ⟨h⟩ else none",
        "",
        "private def runOfCol (tag : String) (S : WordIET ℕ ℕ) (target p r n : ℕ) (doReadout : Bool) : IO Unit := do",
        "  match checkWF S, checkWordPos S with",
        "  | some ⟨hwf⟩, some ⟨hpos0⟩ =>",
        "    let res := elimToWidth target S hwf",
        "    let S' := res.1",
        "    let c := res.2",
        "    let zb := zorichBatches c.kinds",
        "    let (tlen, slen) :=",
        "      if doReadout then",
        "        have hwf' : S'.WellFormed := (elimToWidth_spec target S hwf).1",
        "        have hpos' : ∀ a ∈ S'.top, 0 < (S'.word a).length := elimToWidth_word_pos target S hwf hpos0",
        "        let tl := if hp : p < S'.totalWidth then readoutTourLength S' hwf' hpos' p hp r n else 0",
        "        (tl, spelledLength S' p r n)",
        "      else (0, 0)",
        '    IO.println s!"{tag}\\t{S\'.totalWidth}\\t{c.steps}\\t{c.selfClose}\\t{c.botWins}\\t{c.topWins}\\t{c.equal}\\t{c.removedPerStep.sum}\\t{zb}\\t{tlen}\\t{slen}\\t{c.removedPerStep}"',
        "  | _, _ => throw (IO.userError s!\"well-formedness failed for {tag}\")",
        "",
        "private def runAux (tag : String) (S : WordIET ℕ ℕ) (m n : ℕ) : IO Unit := do",
        "  match checkWF S with",
        "  | some ⟨hwf⟩ =>",
        "    let res := elimToWidth m S hwf",
        "    let S' := res.1",
        "    let c := res.2",
        "    let zb := zorichBatches c.kinds",
        '    IO.println s!"{tag}\\t{S\'.totalWidth}\\t{c.steps}\\t{c.selfClose}\\t{c.botWins}\\t{c.topWins}\\t{c.equal}\\t{c.removedPerStep.sum}\\t{zb}\\t{m}\\t{n}\\t{c.removedPerStep}"',
        "  | none => throw (IO.userError s!\"well-formedness failed for {tag}\")",
        "",
    ]

    expected = []

    # 1. Pure ofColumn cases (exact initial WordIET.ofColumn L, evaluated directly by LeanBwt.Cost)
    for name, text, targets in cases_ofcol:
        L, orig_ptr = bwt_encode(text)
        n = len(text)
        top0, bot0, w0, wd0 = rust_style_iet_of_column(L)
        top_lit = "[" + ", ".join(str(x) for x in top0) + "]"
        bot_lit = "[" + ", ".join(str(x) for x in bot0) + "]"
        ws_lit = "[" + ", ".join(f"({k}, {v})" for k, v in sorted(w0.items())) + "]"
        wds_lit = "[" + ", ".join(
            f"({k}, [{', '.join(str(b) for b in v)}])" for k, v in sorted(wd0.items())
        ) + "]"
        for target in targets:
            res = rust_style_elim(top0, bot0, w0, wd0, target)
            m_final = res["total_width"]
            if m_final > 0:
                p, r, tlen, slen, spelled = rust_style_readout_cost(
                    L, orig_ptr, res["top"], res["bot"], res["width"], res["word"]
                )
                assert spelled == text, f"roundtrip failed for {name}: {spelled!r} != {text!r}"
            else:
                p, r, tlen, slen = 0, 0, 0, 0

            tag = f"ofcol_{name}_t{target}"
            expected.append((tag, res, tlen, slen))
            do_ro = "true" if m_final > 0 else "false"
            lean_lines.append(f"def test_{tag} : IO Unit :=")
            lean_lines.append(
                f'  runOfCol "{tag}" (mkIET {top_lit} {bot_lit} {ws_lit} {wds_lit}) {target} {p} {r} {n} {do_ro}'
            )
            lean_lines.append("")

    # 2. Open auxiliary IET cases (strips + terminal gaps, matching Rust FlatSliceElim::eliminate)
    for name, text, thresh in cases_open_aux:
        L, orig_ptr = bwt_encode(text)
        top0, bot0, w0, wd0, m, n = build_open_aux_iet(L, thresh)
        res = rust_style_elim(top0, bot0, w0, wd0, m)
        assert res["total_width"] == m
        assert sum(res["removed"]) == n
        assert res["self_close"] + res["equal"] == len(top0) - len(res["top"])

        tag = f"aux_{name}"
        expected.append((tag, res, m, n))
        top_lit = "[" + ", ".join(str(x) for x in top0) + "]"
        bot_lit = "[" + ", ".join(str(x) for x in bot0) + "]"
        ws_lit = "[" + ", ".join(f"({k}, {v})" for k, v in sorted(w0.items())) + "]"
        lean_lines.append(f"def test_{tag} : IO Unit :=")
        lean_lines.append(
            f'  runAux "{tag}" (mkIET {top_lit} {bot_lit} {ws_lit} []) {m} {n}'
        )
        lean_lines.append("")

    lean_lines.append("def main : IO Unit := do")
    for tag, _, _, _ in expected:
        lean_lines.append(f"  test_{tag}")
    lean_lines.append("")

    lean_src = "\n".join(lean_lines)
    lean_dir = Path(__file__).resolve().parents[1] / "lean-bwt"
    env = os.environ.copy()
    env["PATH"] = f"{Path.home() / '.elan/bin'}:{env['PATH']}"

    with tempfile.NamedTemporaryFile("w", suffix=".lean", delete=False) as tf:
        tf.write(lean_src)
        tf_path = Path(tf.name)

    try:
        proc = subprocess.run(
            ["lake", "env", "lean", "--run", str(tf_path)],
            cwd=lean_dir,
            env=env,
            capture_output=True,
            text=True,
            check=False,
        )
        if proc.returncode != 0:
            print("Lean stderr:\n", proc.stderr, file=sys.stderr)
            print("Lean stdout:\n", proc.stdout, file=sys.stderr)
            sys.exit(proc.returncode)

        lines = [ln for ln in proc.stdout.strip().splitlines() if "\t" in ln]
        assert len(lines) == len(expected), f"got {len(lines)} lines, expected {len(expected)}"
        out_tsv = Path(__file__).resolve().parent / "results" / "lean-small-block-check.tsv"
        out_tsv.parent.mkdir(parents=True, exist_ok=True)
        with out_tsv.open("w") as f:
            f.write(
                "case\tfinal_m\tsteps\tself_close\tbot_wins\ttop_wins\tequal\tremoved_sum\tzorich_batches\ttour_len\tspelled_len\texact_match\n"
            )
            for ln, (tag, res, exp_tlen, exp_slen) in zip(lines, expected):
                parts = ln.split("\t")
                l_tag = parts[0]
                l_m, l_steps, l_sc, l_bw, l_tw, l_eq, l_rsum, l_zb, l_tlen, l_slen = map(
                    int, parts[1:11]
                )
                l_removed = parts[11]
                r_removed = "[" + ", ".join(str(x) for x in res["removed"]) + "]"
                assert l_tag == tag
                assert l_m == res["total_width"], f"{tag}: m {l_m} != {res['total_width']}"
                assert l_steps == res["steps"], f"{tag}: steps {l_steps} != {res['steps']}"
                assert l_sc == res["self_close"], f"{tag}: sc {l_sc} != {res['self_close']}"
                assert l_bw == res["bot_wins"], f"{tag}: bw {l_bw} != {res['bot_wins']}"
                assert l_tw == res["top_wins"], f"{tag}: tw {l_tw} != {res['top_wins']}"
                assert l_eq == res["equal"], f"{tag}: eq {l_eq} != {res['equal']}"
                assert l_rsum == sum(res["removed"]), f"{tag}: rsum {l_rsum} != {sum(res['removed'])}"
                assert l_zb == res["zorich_batches"], f"{tag}: zb {l_zb} != {res['zorich_batches']}"
                assert l_tlen == exp_tlen, f"{tag}: tlen {l_tlen} != {exp_tlen}"
                assert l_slen == exp_slen, f"{tag}: slen {l_slen} != {exp_slen}"
                assert l_removed == r_removed, f"{tag}: removed list mismatch"
                f.write(
                    f"{tag}\t{l_m}\t{l_steps}\t{l_sc}\t{l_bw}\t{l_tw}\t{l_eq}\t{l_rsum}\t{l_zb}\t{l_tlen}\t{l_slen}\ttrue\n"
                )
                print(
                    f"PASS {tag:34s} m={l_m:3d} steps={l_steps:3d} (sc={l_sc} bw={l_bw} tw={l_tw} eq={l_eq}) "
                    f"rsum={l_rsum:3d} zb={l_zb:3d} tour={l_tlen:3d} spell={l_slen:3d}"
                )
        print(f"\nALL {len(expected)}/{len(expected)} small-block checks EXACTLY MATCH LeanBwt.Cost!")
    finally:
        tf_path.unlink(missing_ok=True)


if __name__ == "__main__":
    main()
