# Browser sign-in (OAuth with PKCE)

The browser comes back to a listener on `127.0.0.1` that exists only for this sign-in. A callback with the wrong state gets an error page, and the wait goes on. The Keychain is tried first on macOS. Elsewhere, or when it refuses, the entry goes to a private file.

<!-- arch:begin diagram -->
```mermaid
sequenceDiagram
  autonumber
  participant ext_user as Person
  participant main as main
  participant auth as auth
  participant auth__loopback as auth::loopback
  participant ext_browser as Browser
  participant ext_gateway as Functorial gateway
  participant auth__creds as auth::creds
  participant ext_keychain as macOS Keychain
  participant ext_credentials as Credentials file
  %% main::run_once
  ext_user->>main: endo auth login
  %% main::run_once
  main->>auth: login
  %% auth::Gateway::login
  auth->>auth__loopback: verifier, state and challenge
  %% auth::Gateway::login
  auth->>ext_browser: open /oauth/authorize
  Note over ext_browser: Sign in, or create an account and subscribe
  %% auth::loopback::handle
  ext_browser->>auth__loopback: GET /callback with code and state
  %% auth::loopback::wait_for_callback
  auth__loopback-->>auth: the code
  %% auth::Gateway::login
  auth->>ext_gateway: POST /oauth/token with the code and verifier
  %% auth::Gateway::login
  ext_gateway-->>auth: access and refresh tokens
  %% auth::Gateway::login
  auth->>ext_gateway: GET /oauth/userinfo
  %% auth::Gateway::login
  auth->>auth__creds: save under the lock
  %% auth::creds::keychain_write
  auth__creds->>ext_keychain: add-generic-password through stdin
  opt the Keychain is not available
  %% auth::creds::Store::write_db
  auth__creds->>ext_credentials: replace the file
  end
  %% auth::Gateway::login
  auth-->>main: Signed in as EMAIL
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | Person → `main`: endo auth login | [`main::run_once`](../../../src/main.rs) |
| 2 | `main` → `auth`: login | [`main::run_once`](../../../src/main.rs) |
| 3 | `auth` → `auth::loopback`: verifier, state and challenge | [`auth::Gateway::login`](../../../src/auth.rs) |
| 4 | `auth` → Browser: open /oauth/authorize | [`auth::Gateway::login`](../../../src/auth.rs) |
| 5 | Browser → `auth::loopback`: GET /callback with code and state | [`auth::loopback::handle`](../../../src/auth/loopback.rs) |
| 6 | `auth::loopback` → `auth`: the code | [`auth::loopback::wait_for_callback`](../../../src/auth/loopback.rs) |
| 7 | `auth` → Functorial gateway: POST /oauth/token with the code and verifier | [`auth::Gateway::login`](../../../src/auth.rs) |
| 8 | Functorial gateway → `auth`: access and refresh tokens | [`auth::Gateway::login`](../../../src/auth.rs) |
| 9 | `auth` → Functorial gateway: GET /oauth/userinfo | [`auth::Gateway::login`](../../../src/auth.rs) |
| 10 | `auth` → `auth::creds`: save under the lock | [`auth::Gateway::login`](../../../src/auth.rs) |
| 11 | `auth::creds` → macOS Keychain: add-generic-password through stdin | [`auth::creds::keychain_write`](../../../src/auth/creds.rs) |
| 12 | `auth::creds` → Credentials file: replace the file | [`auth::creds::Store::write_db`](../../../src/auth/creds.rs) |
| 13 | `auth` → `main`: Signed in as EMAIL | [`auth::Gateway::login`](../../../src/auth.rs) |
<!-- arch:end steps -->
