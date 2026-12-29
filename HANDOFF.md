# Development checkpoint · 0.5.0-dev

A native, gated authentication-agent fixture with standard polkit D-Bus
method signatures, a mock authority and private daemon. Real authorization,
PAM, helper integration, trusted system-bus registration, secure prompt
placement and actual seat remain unimplemented. No host credential or elevated
command is reachable. Run `./target/debug/bd-polkit --fixture`.

Verification: four tests passed, including actual D-Bus introspection,
registration/cancellation, unique-sender denial, duplicate and stale cookie
denial, acknowledgement returning Failed, and short-duration simulation of
timeout returning Cancelled. Strict format, Clippy, docs and headless GPUI
checks passed. Actual mapped fixture and screenshot verified in fresh private
mount/network/PID namespaces with isolated /tmp and Wayland host. No physical
input interaction, real authority, PAM or helper was tested.
