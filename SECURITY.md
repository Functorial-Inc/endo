# Security

Report a vulnerability through GitHub's private vulnerability reporting on this repository, not in a public issue.

What to expect from Endo:

- The agent runs shell commands and edits files with your permissions. File tools stay inside the working directory. The shell does not.
- Local Lean has no sandbox. Elaborating a file can run any code in it, and `endo lean build` runs the build code of the repository you name.
- Claude Code and Codex are started without their own tools, so they act only through Endo's.
- Functorial credentials are kept in the macOS Keychain, or in a file that only you can read. They are sent only to Functorial ID.
- Downloaded tools are pinned by digest or come from signed binary caches. elan and Mathlib's cache tool fetch Lean and Mathlib over HTTPS.
