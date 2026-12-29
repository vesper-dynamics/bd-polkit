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

Official helper follow-up: `./scripts/helper-fixture-check` passed actual
`PolkitAgentSession` calls and the installed helper in a synthetic private
environment. Correct synthetic challenge produced one genuine authority
response with matching cookie/UID; mock denied it and the official completion
reported false. Wrong password and cancellation each produced one challenge,
no authority response, false completion. The helper and permissions were never
modified. Private user/mount/network/PID namespace with synthetic account/PAM
files and private system-socket name under isolated /run; no host authority,
password, file or privilege state accessed. This validates the real helper
boundary, not production authorization or a trusted desktop prompt.

The mock prompt now uses a compact shared titlebar and centered unboxed
content with a persistent development-only/no credentials/no real
authorization warning. Review, acknowledge, cancel and simulated
authority cancellation remain separate actions; the simulation button is
quiet. Explicit keyboard traversal and unique-cookie binding remain.
All four tests, strict check, headless private D-Bus fixture and implicit
invocation refusal passed. Private render test exercises only synthetic
prompt; no actual authorization, real credentials, PAM, host bus or
privileged helper was tested in this pass.
