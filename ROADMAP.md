# Roadmap

- Private mock lifecycle and guarded GPUI review, cancellation and timeout.
- Separately review real system-bus subject/caller verification and polkit
  authentication helper protocol before building any real credential surface.
- Test actual session registration and auth/cancellation only in a disposable
  VM with synthetic accounts. No host agent installation.
