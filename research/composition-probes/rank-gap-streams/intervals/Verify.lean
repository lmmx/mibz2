import LeanBwt.RankGapIntervals

open LeanBwt.RankGapIntervals

def main (args : List String) : IO Unit := do
  let [path] := args | throw (IO.userError "expected a case file")
  for line in (← IO.FS.lines path) do
    let some (limit :: primary :: xs) := (line.splitOn " ").mapM String.toNat?
      | throw (IO.userError s!"bad case {line}")
    let spec := prepare limit primary xs
    let fields := [2, 3, 4, 6, 8, 12, 16].flatMap (fun k => counts k spec)
    IO.println (String.intercalate "\t" (fields.map toString))
