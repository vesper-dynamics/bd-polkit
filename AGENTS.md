# Working on bd-polkit

Develop an authorization prompt against a mock authority.

Follow the [shared rules](../baby-dragon/AGENTS.md). [HANDOFF.md](HANDOFF.md) says what is true now.

**Start in** [docs/architecture.md](docs/architecture.md) and [SECURITY.md](SECURITY.md).

**Rules here**

- Never use host polkit, D-Bus or PAM, capture real credentials, invoke a helper or grant access.
- Keep the private mock explicit, with no authentication success path.
- Bound every request, match the exact pending cookie and check the unique sender for every method.
- Keep UI, protocol, model and private bus independent.
