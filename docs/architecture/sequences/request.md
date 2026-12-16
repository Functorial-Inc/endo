# Authenticated request and token rotation

Refresh tokens work once. Two Endo processes that refresh together would sign each other out, so `auth::Gateway::token` reads the entry again after taking a lock that they share. The rotation runs in its own task, and `auth::finish_refresh` holds the process open until the new pair is saved.

<!-- arch:begin diagram -->
```mermaid
sequenceDiagram
  autonumber
  participant auth as auth
  participant auth__creds as auth::creds
  participant ext_gateway as Functorial gateway
  %% auth::Gateway::token
  auth->>auth__creds: lock, then read the entry
  opt the token ends within 60 s, or was just rejected
  %% auth::Gateway::token
  auth->>ext_gateway: POST /oauth/token with the single-use refresh token
  %% auth::Gateway::token
  ext_gateway-->>auth: a new pair of tokens
  %% auth::Gateway::token
  auth->>auth__creds: save, even if the caller was cancelled
  end
  %% auth::Gateway::send
  auth->>ext_gateway: the request with a bearer token
  opt 401 invalid_token
  %% auth::Gateway::send
  auth->>auth: token(rejected)
  %% auth::Gateway::send
  auth->>ext_gateway: the same request with a fresh token
  end
  %% auth::Gateway::send
  ext_gateway-->>auth: the response
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | `auth` → `auth::creds`: lock, then read the entry | [`auth::Gateway::token`](../../../src/auth.rs) |
| 2 | `auth` → Functorial gateway: POST /oauth/token with the single-use refresh token | [`auth::Gateway::token`](../../../src/auth.rs) |
| 3 | Functorial gateway → `auth`: a new pair of tokens | [`auth::Gateway::token`](../../../src/auth.rs) |
| 4 | `auth` → `auth::creds`: save, even if the caller was cancelled | [`auth::Gateway::token`](../../../src/auth.rs) |
| 5 | `auth` → Functorial gateway: the request with a bearer token | [`auth::Gateway::send`](../../../src/auth.rs) |
| 6 | `auth` → `auth`: token(rejected) | [`auth::Gateway::send`](../../../src/auth.rs) |
| 7 | `auth` → Functorial gateway: the same request with a fresh token | [`auth::Gateway::send`](../../../src/auth.rs) |
| 8 | Functorial gateway → `auth`: the response | [`auth::Gateway::send`](../../../src/auth.rs) |
<!-- arch:end steps -->
