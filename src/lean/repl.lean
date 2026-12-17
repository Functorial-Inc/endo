/-
The Lean side of `endo lean repl` on this machine. It imports its arguments once, then reads one
JSON request per line and answers each with one line that starts with a mark. An environment is
the state a command left, and its number is its place in `states`.
-/
import Lean
open Lean Elab

namespace Endo

partial def imported (stx : Syntax) : Array Name :=
  if stx.isOfKind `Lean.Parser.Module.import then
    stx.getArgs.filterMap fun a => if a.isIdent then some a.getId else none
  else
    stx.getArgs.foldl (fun all a => all ++ imported a) #[]

def place (p : Position) : List (String × Json) :=
  [("line", toJson p.line), ("col", toJson p.column)]

def message (m : Message) : IO Json := do
  let severity := match m.severity with
    | .information => "info"
    | .warning => "warning"
    | .error => "error"
  return Json.mkObj (place m.pos ++ [("severity", severity), ("text", toJson (← m.data.toString))])

/-- The goal of each `sorry`. A tactic `sorry` also runs the term, so each position counts once. -/
def sorries (map : FileMap) (trees : PersistentArray InfoTree) : IO (Array Json) := do
  let mut found : Array (String.Pos.Raw × Json) := #[]
  for tree in trees do
    let goals := tree.foldInfo (init := #[]) fun ctx info all =>
      match info with
      | .ofTacticInfo t =>
        if t.stx.isOfKind ``Lean.Parser.Tactic.tacticSorry then
          all.push (t.stx, do
            let ctx := { ctx with mctx := t.mctxBefore }
            return toString (← ctx.ppGoals t.goalsBefore))
        else all
      | .ofTermInfo t =>
        if t.stx.isOfKind ``Lean.Parser.Term.sorry then
          all.push (t.stx, t.runMetaM ctx do
            let some type := t.expectedType? | return ""
            let goal ← Meta.mkFreshExprMVar type
            return toString (← Meta.ppGoal goal.mvarId!))
        else all
      | _ => all
    for (stx, goal) in goals do
      let some pos := stx.getPos? | continue
      if found.any (·.1 == pos) then continue
      let goal ← try goal catch _ => pure ""
      found := found.push (pos, Json.mkObj (place (map.toPosition pos) ++ [("goal", toJson goal)]))
  return found.qsort (·.1 < ·.1) |>.map (·.2)

def run (state : Command.State) (code : String) : IO (Option Command.State × Json) := do
  let start ← IO.monoMsNow
  let input := Parser.mkInputContext code "<input>"
  let (header, parser, early) ← Parser.parseHeader input
  -- A file that repeats the base environment's imports runs as it is. A command cannot add one.
  let known := state.env.allImportedModuleNames
  let missing := (imported header).filter (!known.contains ·)
  if let some name := missing[0]? then
    let text := s!"{name} is not in this environment, and an input cannot import it"
    let m := Json.mkObj [("line", toJson 1), ("col", toJson 0), ("severity", "error"), ("text", toJson text)]
    return (none, Json.mkObj [("failed", true), ("end", "done"), ("messages", toJson #[m])])
  let state := { state with messages := early, infoState := { enabled := true } }
  let done ← IO.processCommands input parser state
  let after := done.commandState
  let log := early ++ after.messages
  let failed := log.hasErrors
  let messages ← log.toList.mapM message
  let goals ← sorries input.fileMap after.infoState.trees
  let answer := Json.mkObj [("failed", toJson failed), ("end", "done"), ("messages", toJson messages),
    ("sorries", toJson goals), ("ms", toJson ((← IO.monoMsNow) - start))]
  let after := { after with messages := {}, infoState := {} }
  return (if failed then none else some after, answer)

end Endo

unsafe def main (args : List String) : IO Unit := do
  let mark :: imports := args | throw (IO.userError "no mark")
  let stdin ← IO.getStdin
  let stdout ← IO.getStdout
  let say (j : Json) : IO Unit := do
    stdout.putStrLn (mark ++ j.compress)
    stdout.flush
  -- Code that reads input or prints gets neither end of the conversation.
  let _ ← IO.setStdin (IO.FS.Stream.ofBuffer (← IO.mkRef {}))
  let _ ← IO.setStdout (← IO.getStderr)
  enableInitializersExecution
  initSearchPath (← findSysroot)
  let imports := imports.toArray.map fun m => ({ module := m.toName } : Import)
  let env ← importModules (loadExts := true) imports {}
  let mut states := #[Command.mkState env]
  say (Json.mkObj [("session", "local"), ("env", toJson 0)])
  repeat
    let line ← stdin.getLine
    if line.isEmpty then break
    let request ← IO.ofExcept (Json.parse line)
    let code ← IO.ofExcept (request.getObjValAs? String "cmd")
    let on ← IO.ofExcept (request.getObjValAs? Nat "env")
    let some state := states[on]? | throw (IO.userError "no such environment")
    let (next, answer) ← Endo.run state code
    if let some next := next then
      say (answer.setObjVal! "env" (toJson states.size))
      states := states.push next
    else
      say answer
