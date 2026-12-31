# bd-polkit · handoff

Updated 2026-12-31.

## True now

- A prompt fixture with standard polkit signatures on a private bus.
- The official helper was exercised with synthetic accounts and a denying authority.

## Broken or untested

- Cannot authorize anything. The native session borrows the installed KDE agent
  for real prompts.

## Next

- A real agent for the native session, designed with bd-lock's findings.
