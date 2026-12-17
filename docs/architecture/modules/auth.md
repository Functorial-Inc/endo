# `auth`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`auth`](../../../src/auth.rs) | remote | Browser sign-in and every authenticated request to the gateway |
| [`auth::creds`](../../../src/auth/creds.rs) | local | Keep one credential per gateway, in the Keychain or a private file |
| [`auth::loopback`](../../../src/auth/loopback.rs) | remote | PKCE values, and the local listener that receives the redirect |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  agent["agent"]:::core
  auth__Gateway__exchange["Gateway::exchange"]:::remote
  auth__Gateway__login["Gateway::login"]:::remote
  auth__Gateway__logout["Gateway::logout"]:::remote
  auth__Gateway__open["Gateway::open"]:::remote
  auth__Gateway__send["Gateway::send"]:::remote
  auth__Gateway__status["Gateway::status"]:::remote
  auth__Gateway__token["Gateway::token"]:::remote
  auth__Gateway__userinfo["Gateway::userinfo"]:::remote
  auth__checked["checked"]:::remote
  auth__creds__Store__load["creds::Store::load"]:::local
  auth__creds__Store__lock["creds::Store::lock"]:::local
  auth__creds__Store__read_db["creds::Store::read_db"]:::local
  auth__creds__Store__save["creds::Store::save"]:::local
  auth__creds__Store__write_db["creds::Store::write_db"]:::local
  auth__creds__check_dir["creds::check_dir"]:::local
  auth__creds__keychain_delete["creds::keychain_delete"]:::local
  auth__creds__keychain_read["creds::keychain_read"]:::local
  auth__creds__keychain_write["creds::keychain_write"]:::local
  auth__finish_refresh["finish_refresh"]:::remote
  auth__loopback__authorize_url["loopback::authorize_url"]:::remote
  auth__loopback__handle["loopback::handle"]:::remote
  auth__loopback__wait_for_callback["loopback::wait_for_callback"]:::remote
  backend["backend"]:::core
  build["build"]:::remote
  ext_browser(["Browser"]):::external
  ext_credentials(["Credentials file"]):::external
  ext_gateway(["Functorial gateway"]):::external
  ext_keychain(["macOS Keychain"]):::external
  inference["inference"]:::remote
  lean["lean"]:::core
  main["main"]:::entry
  nix["nix"]:::core
  session["session"]:::remote
  spec["spec"]:::core
  tui["tui"]:::ui
  agent --> auth__Gateway__login
  agent --> auth__creds__Store__load
  auth__Gateway__exchange -.-> auth__creds__Store__read_db
  auth__Gateway__exchange -.-> auth__creds__Store__write_db
  auth__Gateway__exchange -.-> auth__creds__keychain_delete
  auth__Gateway__exchange -.-> ext_gateway
  auth__Gateway__login --> auth__Gateway__exchange
  auth__Gateway__login --> auth__Gateway__open
  auth__Gateway__login --> auth__Gateway__userinfo
  auth__Gateway__login -.-> auth__checked
  auth__Gateway__login -.-> auth__creds__Store__lock
  auth__Gateway__login --> auth__creds__Store__save
  auth__Gateway__login --> auth__loopback__authorize_url
  auth__Gateway__login --> auth__loopback__wait_for_callback
  auth__Gateway__login -.-> ext_browser
  auth__Gateway__login -.-> ext_gateway
  auth__Gateway__logout --> auth__creds__Store__load
  auth__Gateway__logout -.-> auth__creds__Store__lock
  auth__Gateway__logout -.-> auth__creds__Store__read_db
  auth__Gateway__logout -.-> auth__creds__Store__write_db
  auth__Gateway__logout -.-> auth__creds__keychain_delete
  auth__Gateway__logout -.-> ext_gateway
  auth__Gateway__send --> auth__Gateway__token
  auth__Gateway__status --> auth__Gateway__send
  auth__Gateway__status --> auth__Gateway__userinfo
  auth__Gateway__status -.-> auth__checked
  auth__Gateway__token --> auth__Gateway__exchange
  auth__Gateway__token -.-> auth__creds__Store__load
  auth__Gateway__token -.-> auth__creds__Store__lock
  auth__Gateway__token --> auth__creds__Store__save
  auth__Gateway__userinfo -.-> ext_gateway
  auth__creds__Store__load --> auth__creds__Store__read_db
  auth__creds__Store__load --> auth__creds__keychain_read
  auth__creds__Store__lock -.-> auth__creds__check_dir
  auth__creds__Store__lock -.-> ext_credentials
  auth__creds__Store__read_db -.-> ext_credentials
  auth__creds__Store__save --> auth__creds__Store__read_db
  auth__creds__Store__save --> auth__creds__Store__write_db
  auth__creds__Store__save --> auth__creds__keychain_delete
  auth__creds__Store__save --> auth__creds__keychain_write
  auth__creds__Store__write_db -.-> auth__creds__check_dir
  auth__creds__Store__write_db -.-> ext_credentials
  auth__creds__check_dir -.-> ext_credentials
  auth__creds__keychain_delete -.-> ext_keychain
  auth__creds__keychain_read -.-> ext_keychain
  auth__creds__keychain_write --> auth__creds__keychain_read
  auth__creds__keychain_write -.-> ext_keychain
  auth__loopback__authorize_url -.-> ext_gateway
  auth__loopback__handle -.-> ext_browser
  auth__loopback__wait_for_callback --> auth__loopback__handle
  backend --> auth__creds__Store__load
  build --> auth__Gateway__open
  build --> auth__Gateway__send
  inference --> auth__Gateway__send
  inference --> auth__checked
  lean --> auth__Gateway__send
  lean --> auth__checked
  main --> auth__Gateway__login
  main --> auth__Gateway__logout
  main --> auth__Gateway__open
  main --> auth__Gateway__status
  main --> auth__creds__Store__load
  main --> auth__finish_refresh
  nix --> auth__Gateway__send
  nix --> auth__checked
  session --> auth__Gateway__send
  spec --> auth__Gateway__open
  tui --> auth__Gateway__login
  tui --> auth__Gateway__open
  tui --> auth__Gateway__send
  tui --> auth__creds__Store__load
  tui --> auth__finish_refresh
  classDef entry stroke:#6b4bd6,stroke-width:2px
  classDef ui stroke:#2f6bff,stroke-width:2px
  classDef core stroke:#1d6b45,stroke-width:2px
  classDef remote stroke:#c4742b,stroke-width:2px
  classDef local stroke:#8a5a00,stroke-width:2px
  classDef external stroke:#7b7f8c,stroke-width:2px
```
<!-- arch:end calls -->

## Annotated items

<!-- arch:begin items -->
| Item | Purpose |
| --- | --- |
| [`auth::finish_refresh`](../../../src/auth.rs) | Wait for a token rotation to be saved before the process ends |
| [`auth::Gateway`](../../../src/auth.rs) | One gateway origin, its credential store and an HTTP client |
| [`auth::Gateway::open`](../../../src/auth.rs) | Choose the origin from the flag and the environment |
| [`auth::Gateway::exchange`](../../../src/auth.rs) | Trade a code or a refresh token for tokens |
| [`auth::Gateway::token`](../../../src/auth.rs) | A usable access token, refreshed under a lock that every Endo process shares |
| [`auth::Gateway::send`](../../../src/auth.rs) | Attach the token, and retry once if the gateway calls it invalid |
| [`auth::Gateway::userinfo`](../../../src/auth.rs) | Ask who is signed in |
| [`auth::Gateway::login`](../../../src/auth.rs) | Sign in through the browser and store the tokens |
| [`auth::Gateway::status`](../../../src/auth.rs) | Print the account, its roles and plans |
| [`auth::Gateway::logout`](../../../src/auth.rs) | Revoke the refresh token and forget the credential |
| [`auth::checked`](../../../src/auth.rs) | Turn an HTTP failure into one sentence with a next step |
| [`auth::creds::Secret`](../../../src/auth/creds.rs) | A token that never prints itself |
| [`auth::creds::Store`](../../../src/auth/creds.rs) | Where credentials live |
| [`auth::creds::Store::load`](../../../src/auth/creds.rs) | Read an entry, the Keychain first |
| [`auth::creds::Store::save`](../../../src/auth/creds.rs) | Write an entry, and remove the stale copy in the other place |
| [`auth::creds::Store::read_db`](../../../src/auth/creds.rs) | Read the file, refusing symbolic links and other owners |
| [`auth::creds::Store::write_db`](../../../src/auth/creds.rs) | Replace the file atomically |
| [`auth::creds::Store::lock`](../../../src/auth/creds.rs) | Hold an exclusive lock across "re-read, refresh, write" |
| [`auth::creds::check_dir`](../../../src/auth/creds.rs) | Require a directory only this user can write |
| [`auth::creds::keychain_read`](../../../src/auth/creds.rs) | Read an entry from the Keychain |
| [`auth::creds::keychain_write`](../../../src/auth/creds.rs) | Write an entry through stdin, then read it back |
| [`auth::creds::keychain_delete`](../../../src/auth/creds.rs) | Remove an entry from the Keychain |
| [`auth::loopback::authorize_url`](../../../src/auth/loopback.rs) | The address the browser opens |
| [`auth::loopback::Callback`](../../../src/auth/loopback.rs) | How the browser came back: a code, a denial or an error |
| [`auth::loopback::handle`](../../../src/auth/loopback.rs) | Answer one callback, and only with the right state |
| [`auth::loopback::wait_for_callback`](../../../src/auth/loopback.rs) | Serve the callback until it arrives or 15 minutes pass |
<!-- arch:end items -->
