import LeanBwt.RankGaps

open LeanBwt.RankGaps

def main (args : List String) : IO Unit := do
  let [path] := args | throw (IO.userError "expected case file")
  for line in (← IO.FS.lines path) do
    let some (limit :: primary :: xs) := (line.splitOn " ").mapM String.toNat?
      | throw (IO.userError s!"bad case {line}")
    let c := count limit primary xs
    let fields := [c.n, c.rawRuns, c.cap127, c.rawStrips, c.thinRuns, c.m,
      c.mark, c.strips, c.domainGaps, c.imageGaps, c.widest, c.nodes]
    IO.println (String.intercalate "\t" (fields.map toString))
