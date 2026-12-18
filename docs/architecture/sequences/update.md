# Updating Endo

Release downloads carry no credential. The old executable stays in place until the new one has passed its checksum and reported the expected version.

<!-- arch:begin diagram -->
```mermaid
sequenceDiagram
  autonumber
  participant update as update
  participant ext_releases as Release site
  participant ext_executable as Endo executable
  Note over update: Started by endo update, or by /update in the chat or the spec editor
  %% update::install
  update->>ext_releases: GET /releases/latest
  %% update::install
  ext_releases-->>update: vX.Y.Z
  opt it is newer than this build
  %% update::install
  update->>ext_releases: GET SHA256SUMS
  %% update::install
  update->>ext_releases: GET endo-TARGET.tar.gz
  %% update::install
  update->>update: compare SHA-256
  %% update::install
  update->>ext_executable: unpack beside it and run --version
  %% update::install
  update->>ext_executable: rename over it
  end
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | `update` → Release site: GET /releases/latest | [`update::install`](../../../src/update.rs) |
| 2 | Release site → `update`: vX.Y.Z | [`update::install`](../../../src/update.rs) |
| 3 | `update` → Release site: GET SHA256SUMS | [`update::install`](../../../src/update.rs) |
| 4 | `update` → Release site: GET endo-TARGET.tar.gz | [`update::install`](../../../src/update.rs) |
| 5 | `update` → `update`: compare SHA-256 | [`update::install`](../../../src/update.rs) |
| 6 | `update` → Endo executable: unpack beside it and run --version | [`update::install`](../../../src/update.rs) |
| 7 | `update` → Endo executable: rename over it | [`update::install`](../../../src/update.rs) |
<!-- arch:end steps -->
