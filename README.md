# Baby Dragon Authentication Agent

<img src="assets/repo-mark.svg" align="right" width="96" alt="Baby Dragon authentication mark">

Native GPUI development fixture for the polkit authentication-agent protocol.
A locally spawned, disposable mock authority exchanges genuine D-Bus
Registration, BeginAuthentication and CancelAuthentication messages with
the agent on an isolated private bus.

**This is not a real authorization agent.** It never connects to the host
system or session bus, invokes PAM or an authentication helper, accepts
passwords, starts privileged commands, or grants permissions. Acknowledging
the displayed synthetic challenge ends with an explicit D-Bus failure.
Cancellation and timeout are explicit cancelled results.

```sh
cargo build --locked
./target/debug/bd-polkit --fixture
./scripts/check
./scripts/visual-smoke # optional private, nested Wayland fixture
```

Select a synthetic identity, then Review challenge and Acknowledge fixture.
Cancel locally or simulate authority cancellation. The presentation is an
ordinary mock GPUI window, not a trusted desktop authentication prompt.

[Architecture](docs/architecture.md) · [Security](SECURITY.md) · [Handoff](HANDOFF.md)

MIT licensed. Part of [Baby Dragon](https://github.com/vesper-dynamics/baby-dragon).
