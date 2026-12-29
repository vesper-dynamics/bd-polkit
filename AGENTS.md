# Work on bd-polkit

Read architecture, security and handoff. Never use host polkit/D-Bus/PAM,
capture real credentials, invoke a helper or grant access. Keep the private
mock explicit; no authentication success path. Bounded request validation and
exact pending-cookie decisions; check the unique sender for every method.
Keep the UI, protocol, model and private bus independent. Run ./scripts/check.
Use a fresh private mount/net/PID namespace and /tmp for graphical tests.
Commit with Agent and Requested-by trailers.
