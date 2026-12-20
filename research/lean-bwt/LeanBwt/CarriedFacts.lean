module

public import LeanBwt.Cost

/-!
# Eligibility counts for handing information to the next decode stage

These are counts on event traces, independent of the unit prices. A list of
selectors is coalesced. A list of fast entries includes only lookups that
actually emitted the whole entry. Widths in the terminal trace precede the
splice. A page follows one anchored chase segment. A settlement event
precedes any movement of bytes. See the executable cross-check in
`research/composition-probes/carried-facts` for the trace schema.
-/

@[expose] public section

namespace LeanBwt.CarriedFacts

def yes (b : Bool) : ℕ := if b then 1 else 0

/-- H1. Distinct ordered pairs require separate tables, including pairs
used only once. -/
def seams (xs : List ℕ) : List ℕ :=
  let pairs := xs.zip xs.tail
  [xs.length, pairs.length, pairs.eraseDups.length]

/-- H4. Signatures contain table mode, alphabet size and all code lengths
in symbol order. Compare a previous signature against the current one. -/
def signatures (xs : List ℕ) : List ℕ :=
  let n := xs.headD 0
  let a := xs.tail.take n
  let rest := xs.tail.drop n
  let b := rest.take (rest.headD 0 + 1) |>.tail
  let c := rest.drop (rest.headD 0 + 1)
  [a.length, yes (a == b), yes (a == c)]

/-- H2. A recorded entry has count in the high bits and the first two
emitted symbols in the next two bytes, in emission order. -/
def coissued (xs : List ℕ) : List ℕ :=
  let eligible := xs.headD 257 ≤ 240
  let entries := xs.tail
  let near := fun (x : ℕ) => 2 ≤ x % 256 && x % 256 ≤ 9
  let pairs := entries.filter fun x => x / 65536 ≥ 2
  [entries.length, pairs.length, if eligible then
    pairs.countP fun x => near (x / 256) && near x else 0]

/-- Four RUNA digits following a literal give width 16. Replacing any
by RUNB or adding a fifth digit gives a thick run. -/
def thick (digits : List ℕ) : Bool :=
  digits.length > 4 || (digits.length == 4 && digits.contains 1)

/-- A thin-only word handles its interior literals. Its last literal
always uses the ordinary cross-boundary path. -/
def certified (xs : List ℕ) : ℕ :=
  let starts := ((xs.zipIdx.filter fun p => p.1 > 1).map Prod.snd).dropLast
  if (starts.any fun i => thick (((xs.drop (i+1)).takeWhile fun v => v ≤ 1)))
  then 0 else starts.length

/-- M2. Group from the left within a bitmap word. A real fourth width
is needed if a digit follows the fourth move, including in the next word. -/
def packets (xs : List ℕ) : ℕ × ℕ := Id.run do
  let mut streak := 0
  let mut total := 0
  let mut units := 0
  for ((x, next), i) in (xs.zip (xs.tail ++ [2])).zipIdx do
    if i % 64 == 0 then streak := 0
    streak := if x == 2 then streak + 1 else 0
    if streak == 4 then
      total := total + 1
      if next > 1 then units := units + 1
      streak := 0
  return (total, units)

/-- H3, M1, M2. Payload excludes EOB. A short final word stays ordinary. -/
def symbols (xs : List ℕ) : List ℕ :=
  let data := xs.tail
  let full := (data.toChunks 64).filter fun w => w.length == 64
  let cs := full.map certified
  let ps := packets data
  [data.length, data.countP (· > 1), full.length,
   if xs.headD 257 ≤ 130 then full.length else 0, cs.countP (· > 0),
   cs.sum, ps.1, ps.2]

/-- P1, P2. The header bit indicates a primary inserted in postprocessing.
The record byte follows its width in order of significance. -/
def thin (xs : List ℕ) : List ℕ := Id.run do
  let mut m := 0
  let mut singles := 0
  let mut streaks := 0
  let mut crossing := 0
  let mut last := false
  for r in xs.tail do
    let w := r % 256
    if w == 1 then
      singles := singles + 1
      if !last then streaks := streaks + 1
    last := w == 1
    if m / 65536 != (m + w - 1) / 65536 then crossing := crossing + 1
    m := m + w
  return [xs.tail.length, m, yes (xs.headD 0 != 0), m / 65536, crossing,
          singles, streaks, xs.tail.length - singles]

/-- P3. The initial page is zero. A jump over multiple empty pages
requires just one new record. -/
def changes (xs : List ℕ) (size : ℕ) : ℕ :=
  ((0 :: xs).zip xs).countP fun p => p.1 / size != p.2 / size

def bucket (xs : List ℕ) : List ℕ :=
  [yes (!xs.isEmpty), changes xs 256, changes xs 65536]

/-- I1–I3. Initial node flags are bit 0 for top and bit 1 for bottom.
The competing tails are x on top and y on bottom. Their other appearances
may already be in the terminal prefixes. Equal widths replace y by x on
top. The tape fields are the original packed operands and original stop. -/
def splices (xs : List ℕ) : List ℕ := Id.run do
  let n := xs.headD 0
  let fs := xs.tail.take n
  let mut a := (fs.map fun f => f % 2 == 1).toArray
  let mut b := (fs.map fun f => f / 2 == 1).toArray
  let mut steps := 0
  let mut strictA := 0
  let mut strictB := 0
  let mut taggedA := 0
  let mut taggedB := 0
  let mut done := 0
  let mut rows := 0
  let mut puts := 0
  let mut tail := 0
  let mut saved := 0
  let mut adjacent := 0
  let mut adjacentBytes := 0
  let mut escape := 0
  for group in (xs.tail.drop n).toChunks 7 do
    let [x,y,u,v,l,r,last] := group | continue
    steps := steps + 1
    if x == y then continue
    let ta := a[y]?.getD false
    let tb := b[x]?.getD false
    if ta && tb then
      done := done + 1
      rows := rows + min u v
    if u > v then
      strictB := strictB + 1
      taggedB := taggedB + yes tb
      b := b.setIfInBounds y tb
    else
      if u < v then
        strictA := strictA + 1
        taggedA := taggedA + yes ta
      a := a.setIfInBounds x ta
    if l == 0 || r == 0 then continue
    puts := puts + 1
    let i := l / 524288
    let j := r / 524288
    if i + j ≥ 8191 then
      escape := escape + 1
      continue
    let e := l % 524288 + i
    if e == last then
      tail := tail + 1
      saved := saved + i
    if e == r % 524288 then
      adjacent := adjacent + 1
      adjacentBytes := adjacentBytes + i + j
  return [fs.countP (fun f => f % 2 == 1), fs.countP (· ≥ 2), steps,
          strictA, strictB, taggedA, taggedB, done, rows, puts, tail,
          saved, adjacent, adjacentBytes, escape]

/-- Split a band whenever the source epoch changes. -/
def widths (xs : List ℕ) (size : ℕ) : List ℕ := Id.run do
  let mut rev := []
  let mut width := 0
  let mut prev := 0
  for x in xs do
    if width != 0 && x / size != prev then
      rev := width :: rev
      width := 0
    width := width + 1
    prev := x / size
  return if width == 0 then [] else (width :: rev).reverse

/-- V3. A low flag on a source denotes the last position of its thin run.
Both translations must be inside this band and the same run. -/
def overlap (d : ℕ) (xs : List ℕ) : ℕ := Id.run do
  let mut total := 0
  let mut skip := false
  for ((x,y),i) in (xs.zip xs.tail).zipIdx do
    if skip then
      skip := false
    else if x == 2 * (d+i+1) && y / 2 == d+i+2 then
      total := total + 1
      skip := true
  return total

/-- W1, W2, P3, V1–V3. Counts include real epoch clips and every
overlapping store. The second header field is the half-map cut. -/
def band (xs : List ℕ) : List ℕ := Id.run do
  let d := xs.headD 0
  let half := xs.tail.headD 0
  let data := xs.drop 2
  let q := data.map (· / 2)
  let ws := widths q 65536
  let mut extra := 0
  let mut split := 0
  let mut p := d
  for w in ws do
    extra := extra + ((p + w - 1) / 4096 - p / 4096)
    if p < half && p + w > half then split := split + 1
    p := p + w
  let padded := ws.map fun w => (w+7) / 8
  let stores := ws.map fun w => if w < 4 then w else if w < 8 then 2 else (w+7)/8
  return [1, q.length, ws.length, ws.countP (· < 4),
          ws.countP (fun w => 4 ≤ w && w < 8), ws.countP (· ≥ 8),
          stores.sum, padded.sum, 8 * padded.sum - q.length,
          (widths q 256).length, extra, split, overlap d data]

/-- V2. Remap complete epochs only. Preserve every 16-row line. -/
def colour (m x : ℕ) : ℕ :=
  if x / 65536 < m / 65536 then x ^^^ (((x / 16384) % 4) * 4096) else x

/-- Four-way LRU with 1024 sets. Hits promote, misses evict the oldest
line of the same set. This is a trace model, independent of prefetch. -/
def misses (xs : List ℕ) : ℕ := Id.run do
  let mut sets : Array (List ℕ) := Array.replicate 1024 []
  let mut total := 0
  for x in xs do
    let line := x / 16
    let s := line % 1024
    let old := sets[s]?.getD []
    if !old.contains line then total := total + 1
    sets := sets.setIfInBounds s (line :: (old.erase line).take 3)
  return total

/-- V1, V2. The canonical visit order includes the closing arc. -/
def visits (xs : List ℕ) : List ℕ :=
  let m := xs.length
  let half := m / 2
  let hits := (xs.zip (xs.rotateLeft 1)).countP fun p => p.1 < half && p.2 ≥ half
  [half, hits, misses xs, misses (xs.map (colour m))]

/-- V4 and S1–S3. The header gives the successor width and number of
slots, followed by length×65536 + code. Stop is reserved for anchors.
For 17..64 the old copy issues four XMM moves. Above 64 there is a
full extra overlapping pair of YMM moves, including on exact multiples. -/
def page (xs : List ℕ) : List ℕ :=
  let bits := xs.headD 20
  let slots := xs.tail.headD 0
  let data := xs.drop 2
  let lens := data.map (· / 65536)
  let longs := lens.filter (· > 16)
  let compact := slots ≤ 8192 ∧ slots + 8192 ≤ min 65535 (2 ^ (32 - bits) - 1)
  let pairs := (data.toChunks 2).countP fun pair =>
    pair.length == 2 && pair.all fun y => y / 65536 == 1 && y % 65536 < 128
  [1, data.length, lens.sum, pairs, if compact then data.length else 0,
   if compact then longs.length else 0, longs.length, longs.sum,
   longs.countP (· ≤ 64),
   (longs.map fun v => if v ≤ 64 then 4 else 2 * (v / 64 + 1)).sum,
   (longs.map fun v => (v+31) / 32).sum, (longs.map fun v => (32 - v%32)%32).sum]

/-- First start of a quartet, or the input length on a miss. -/
def quartet (xs : List ℕ) : ℕ :=
  let windows := (xs.zip xs.tail).zip ((xs.drop 2).zip (xs.drop 3))
  let i := windows.findIdx fun ((a,b),(c,d)) => a == b && b == c && c == d
  if i < windows.length then i else xs.length

/-- R1. Even on a clean word the seams have to be inspected. Credit
only 64-byte groups between them, with ideal alignment. -/
def interior (xs : List ℕ) : List ℕ :=
  let w := xs.headD 0
  let word := xs.tail
  let ticks := if quartet word == word.length then (word.length - 6) / 64 else 0
  [1, word.length, w, w * ticks]

/-- R2, R3. Refuse the entire prefix on a dirty final seam. On a hit,
roll back a further vector before handing off CRC state. -/
def tile (xs : List ℕ) : List ℕ :=
  let data := xs.drop 2
  let n := data.length - xs.headD 0
  let seam := data.drop (n - 3)
  let bad := quartet seam != seam.length
  let hit := quartet (data.take n)
  let clean := !bad && hit == n
  let ticks := if bad || clean then 0 else hit / 64 - 1
  [1, n, yes bad, yes clean, yes (clean && xs.tail.headD 0 != 0),
   yes (ticks > 0), 64 * ticks]

/-- S2. Measure the actual PB6 calls, with the readable output limit
minus the true end. A conflict keeps the original bounded copy. -/
def copies (xs : List ℕ) : List ℕ := Id.run do
  let mut calls := 0
  let mut conflicts := 0
  let mut old := 0
  let mut fresh := 0
  let mut extra := 0
  for p in xs.toChunks 2 do
    let [n, room] := p | continue
    calls := calls + 1
    let slack := (32 - n%32)%32
    if room < slack then
      conflicts := conflicts + 1
    else
      old := old + (if n ≤ 64 then 4 else 2 * (n/64+1))
      fresh := fresh + (n+31)/32
      extra := extra + slack
  return [calls, conflicts, old, fresh, extra]

/-- Audit only. Reproduce the inner checked remainder after a LONG
crosses a 16-byte-per-code bound in the old unfused evacuated loop.
A chunk entering the outer checked case had a working counter. -/
def remainder (xs : List ℕ) : List ℕ := Id.run do
  let mut room := xs.sum
  let mut missed := 0
  for page in xs.toChunks 256 do
    let mut pending := page.length
    let mut fast := decide (16 * pending ≤ room)
    let mut inner := false
    for n in page do
      room := room - n
      pending := pending - 1
      if inner && n > 16 then missed := missed + 1
      if fast && n > 16 && 16 * pending > room then
        inner := true
        fast := false
  return [missed]

/-- The tag is part of the small-block cross-check format. -/
def counts (tag : ℕ) : List ℕ → List ℕ :=
  match tag with
  | 0 => seams
  | 1 => signatures
  | 2 => coissued
  | 3 => symbols
  | 4 => thin
  | 5 => bucket
  | 6 => splices
  | 7 => band
  | 8 => visits
  | 9 => page
  | 10 => interior
  | 11 => tile
  | 12 => copies
  | 13 => remainder
  | _ => fun _ => []

end LeanBwt.CarriedFacts
