import LeanBwt.AdditionalFacts

open LeanBwt.AdditionalFacts

def main (args : List String) : IO Unit := do
  let [path] := args | throw (IO.userError "expected a case file")
  for line in (← IO.FS.lines path) do
    let some (tag :: xs) := (line.splitOn " ").mapM String.toNat?
      | throw (IO.userError s!"bad case {line}")
    IO.println (String.intercalate "\t" ((counts tag xs).map toString))
