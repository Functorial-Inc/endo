# `backend`

`backend::switch` is what `/agents` calls. Its choice lasts for the process
and is saved unless `ENDO_INFERENCE` is set. A saved name that is no longer in
`agents.json` still opens, and the next message says how to choose another.

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`backend`](../../../src/backend.rs) | core | Which agent answers the model calls, and where Lean checks run |
<!-- arch:end files -->

<!-- arch:begin calls -->
```mermaid
flowchart LR
  agent["agent"]:::core
  auth__creds__Store__load["auth::creds::Store::load"]:::local
  backend__agents["agents"]:::core
  backend__choose["choose"]:::core
  backend__chosen["chosen"]:::core
  backend__current["current"]:::core
  backend__find["find"]:::core
  backend__listing["listing"]:::core
  backend__programs["programs"]:::core
  backend__ready["ready"]:::core
  backend__save["save"]:::core
  backend__saved["saved"]:::core
  backend__switch["switch"]:::core
  backend__upgrade_lean["upgrade_lean"]:::core
  backend__validate["validate"]:::core
  build["build"]:::remote
  ext_dot_endo(["~/.endo"]):::external
  inference["inference"]:::remote
  lean["lean"]:::core
  main["main"]:::entry
  nix["nix"]:::core
  session["session"]:::remote
  spec["spec"]:::core
  tui["tui"]:::ui
  agent --> backend__current
  backend__agents --> backend__find
  backend__agents --> backend__programs
  backend__choose -.-> backend__agents
  backend__choose -.-> backend__programs
  backend__choose --> backend__saved
  backend__chosen --> backend__saved
  backend__current --> backend__saved
  backend__listing --> backend__agents
  backend__listing --> backend__current
  backend__programs -.-> ext_dot_endo
  backend__ready -.-> auth__creds__Store__load
  backend__ready --> backend__current
  backend__save -.-> ext_dot_endo
  backend__saved -.-> ext_dot_endo
  backend__switch --> backend__agents
  backend__switch -.-> backend__programs
  backend__switch --> backend__save
  backend__upgrade_lean --> backend__save
  backend__upgrade_lean --> backend__saved
  backend__validate -.-> backend__agents
  backend__validate -.-> backend__programs
  build --> backend__current
  inference --> backend__current
  inference --> backend__find
  inference --> backend__programs
  lean --> backend__current
  main --> backend__choose
  main --> backend__save
  main --> backend__validate
  nix --> backend__current
  session --> backend__current
  spec --> backend__agents
  spec --> backend__current
  spec --> backend__find
  spec --> backend__ready
  spec --> backend__switch
  tui --> backend__agents
  tui --> backend__chosen
  tui --> backend__current
  tui --> backend__find
  tui --> backend__listing
  tui --> backend__save
  tui --> backend__switch
  tui --> backend__upgrade_lean
  classDef entry stroke:#6b4bd6,stroke-width:2px
  classDef ui stroke:#2f6bff,stroke-width:2px
  classDef core stroke:#1d6b45,stroke-width:2px
  classDef remote stroke:#c4742b,stroke-width:2px
  classDef local stroke:#8a5a00,stroke-width:2px
  classDef external stroke:#7b7f8c,stroke-width:2px
```
<!-- arch:end calls -->

<!-- arch:begin items -->
| Item | Purpose |
| --- | --- |
| [`backend::Inference`](../../../src/backend.rs) | The agent that writes the next message. Endo keeps the conversation and runs the tools |
| [`backend::Program`](../../../src/backend.rs) | A command from agents.json that reads the conversation on stdin and answers on stdout |
| [`backend::programs`](../../../src/backend.rs) | The agents that the user added. A project cannot add one, because it is a command to run |
| [`backend::Entry`](../../../src/backend.rs) | One row of /agents |
| [`backend::agents`](../../../src/backend.rs) | Every agent that /agents offers, and what is wrong with agents.json, if anything |
| [`backend::listing`](../../../src/backend.rs) | The agents as text, with the current one marked |
| [`backend::switch`](../../../src/backend.rs) | Swap the agent for the next message. The conversation and the document stay |
| [`backend::Backends`](../../../src/backend.rs) | The chosen providers. Without a choice, everything runs on Functorial |
| [`backend::choose`](../../../src/backend.rs) | Change the parts of the choice that were named |
| [`backend::saved`](../../../src/backend.rs) | The saved choice, if there is a readable one |
| [`backend::current`](../../../src/backend.rs) | The providers for the next call |
| [`backend::ready`](../../../src/backend.rs) | Check for a Functorial sign-in only if the next step needs one |
| [`backend::chosen`](../../../src/backend.rs) | Has anyone chosen yet, here or in the environment |
| [`backend::validate`](../../../src/backend.rs) | Reject a misspelled environment choice instead of using another provider |
| [`backend::save`](../../../src/backend.rs) | Remember the choice |
| [`backend::upgrade_lean`](../../../src/backend.rs) | Move Lean to Functorial after a sign-in, if it was local |
| [`backend::find`](../../../src/backend.rs) | Find a program on the PATH |
<!-- arch:end items -->
