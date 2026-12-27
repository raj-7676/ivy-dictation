# For AI coding agents

Read [IVY.md](IVY.md) first. It is the source of truth: how Ivy works, the known traps, and how to build and test it.
[ARCHITECTURE.md](ARCHITECTURE.md) says which file does what.

- Check your work with `npx tsc --noEmit`, and `cargo test --lib -- --test-threads=1` in `src-tauri`.
- Ivy is offline. Add no network calls, telemetry or accounts.
- Every number and message in the window must be what the app really does.
- Don't run `rustfmt` over whole files; keep a change small.
- Update IVY.md when you change something it describes.
