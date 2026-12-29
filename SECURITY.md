# Security boundary

Development fixture only. The private D-Bus mock is not a login manager,
trusted authentication surface or authority. It cannot accept a password or
authorize a command, and it never contacts host polkit or a privileged helper.
No automatic registration outside its own generated local socket. Explicit
`--fixture` or headless test mode must be supplied. Do not install or configure
this as a system authentication agent. No password or identity input exists;
fixed fixture identity labels are not real system identities.

Report problems in the repository issue tracker. Do not post private logs or
credentials.
