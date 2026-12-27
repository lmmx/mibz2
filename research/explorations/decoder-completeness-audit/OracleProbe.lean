import OracleCheck

/- One line per observation, preserving the bytes preceding any error. -/
open LeanBwt.Parallel

def showPos (p : Option ℕ) := p.elim "-" toString

def resultLine (d : List UInt8) : String :=
  let (blocks,err) := seqDecodePrefix Audit.Join.oracle d
  let payload := String.intercalate "," (blocks.flatten.map toString)
  let status := match err with
    | none => "ok"
    | some e => s!"{showPos e.block} {showPos e.bit} {reprStr e.kind}"
  status ++ "|" ++ payload

def main : IO Unit := do
  let stdin ← IO.getStdin
  repeat
    let row ← stdin.getLine
    if row.isEmpty then break
    let bytes := (row.trimAscii.toString.splitOn " ").filterMap String.toNat?
    IO.println (resultLine (bytes.map Nat.toUInt8))
