# Ownership and protocol

- `private_bus.rs`: create a private temporary directory and Unix socket; run
  the trusted local dbus-daemon with an empty environment and no service
  activation. Limit D-Bus message size to 64 KiB; reap only the owned daemon.
- `fixture.rs`: own a private mock authority and agent connection. Register a
  synthetic unix-session subject and unregister on exit. The authority has
  the real interface name only on this private bus. No endpoint argument or
  inherited address can route to the host. A worker sends genuine method calls
  to the agent's unique D-Bus name.
- `protocol.rs`: expose the standard
  `org.freedesktop.PolicyKit1.AuthenticationAgent` methods
  `BeginAuthentication(sssa{ss}sa(sa{sv}))` and
  `CancelAuthentication(s)`. Check the private authority's unique sender
  before validation. One outstanding synthetic request; no action/identity
  outside the whitelisted fixture, duplicate identity, control characters or
  long cookie. Await reviewed acknowledgement, cancellation or a 60-second
  timeout. Return a D-Bus Failed/Cancelled/NotAuthorized error, never success.
- `model.rs`: immutable cloned display snapshots; a pending request is bound
  to its exact cookie. A stale UI snapshot or wrong identity cannot complete
  a later request. No real credentials or persisted data.
- `view.rs`: shared GPUI styling and native draggable chrome, synthetic
  identity choice, distinct Review and Acknowledge, Cancel and mock authority
  cancellation. Requests are not logged, no actual access is granted.

A production agent needs a separately reviewed trusted system-bus registration,
verified caller/session and authorization scope, a real polkit-authentication
helper with safe cancellation/credential lifecycle, secure prompt placement
and full native seat/VM validation. These are intentionally absent.
