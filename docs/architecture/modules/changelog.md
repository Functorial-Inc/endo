# `changelog`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`changelog`](../../../src/changelog.rs) | core | What each release changed, compiled in from CHANGELOG.md |
<!-- arch:end files -->

<!-- arch:begin calls -->
```mermaid
flowchart LR
  changelog__show["show"]:::core
  spec["spec"]:::core
  tui["tui"]:::ui
  spec --> changelog__show
  tui --> changelog__show
  classDef ui stroke:#2f6bff,stroke-width:2px
  classDef core stroke:#1d6b45,stroke-width:2px
```
<!-- arch:end calls -->

<!-- arch:begin items -->
| Item | Purpose |
| --- | --- |
| [`changelog::show`](../../../src/changelog.rs) | The Markdown /changelog shows. Newest last, because a transcript is read from the bottom |
<!-- arch:end items -->
