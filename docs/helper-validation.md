# Official helper boundary and production acceptance

The normal `bd-polkit --fixture` entry point remains inert. It cannot use
a real system bus, accepts no passwords, and every acknowledgement ends in
failure. Separately, `fixtures/helper_fixture.c` verifies the official
`polkit_agent_session_new`, `initiate`, request/response, cancel and completed
API through the locally installed polkit helper. The test script:

- Compiles a temporary uninstalled C test client, checks direct invocation
  outside the fixture is refused, and runs inside a fresh non-initial user,
  mount, network and PID namespace with private `/etc`, `/run`, `/tmp` and
  `/var/log`.
- Creates synthetic passwd/shadow/PAM entries, local-file NSS only, and
  actual `pam_unix.so` auth/account stack, no host files consulted. A fixed
  synthetic password is never passed in argv or environment.
- Starts its own D-Bus daemon with the ordinary system socket name only
  inside masked `/run`. This is necessary because the helper sanitizes its
  inherited environment. No host system bus path is reachable. No service
  activation directories. The mock authority is registered only on that bus.
- Uses the official installed helper via the library's supported path,
  never copies/modifies/re-permissions it or bypasses helper checks.
- Correct synthetic challenge yields an actual helper authority response
  for the exact synthetic UID and cookie, verified in the mock. All responses
  are denied. Wrong password and cancellation yield no authority response.
  Every completed result must say authorization not gained; timeouts,
  malformed identity/cookie and missing expected response fail the test.

A real agent should integrate the official PolkitAgentSession API rather than
reimplementing or spawning an unchecked password helper. Before enabling:

1. Trust only an explicitly configured system service and validate that
   the active seat/session belongs to the caller. Register on the real
   authority only after this and surface/backend validation pass.
2. Resolve the authority's real unique owner (monitor owner changes); reject
   forged senders, stale cookies, unexpected identities and concurrent
   challenges. Display the trusted action identity and requesting subject,
   not arbitrary client-provided text as authorization.
3. Bind exactly one selected identity and attempt to the authority request
   and official helper session. Route secret input exclusively to that
   isolate: never arguments, environment, clipboard, IME history, logs or
   persistence. Enforce cancel/timeout; helper success without matching
   authority completion is not permission.
4. Run a complete disposable-VM acceptance suite including real authority,
   synthetic accounts, helper cancellation/timeout/crash, malicious peers,
   owner replacement, incorrect credentials, denial after success, prompt
   teardown, lock/suspend and foreground session replacement. Verify the
   requesting application gets permission only from the actual authority,
   not from the agent UI.

Production registration, real credentials, trusted secure surfaces, and
actual object-level policy evaluation are unimplemented. No host automation
or privileged installation is part of the fixture.
