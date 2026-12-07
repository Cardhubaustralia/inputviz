## What does this change?

<!-- One or two sentences. Link issues with "Closes #123". -->

## How was it tested?

<!-- Automated tests added/updated, and anything you checked by hand.
     For hardware/OBS changes, paste the relevant part of docs/TESTING.md. -->

## Screenshots

<!-- For visual changes (overlay, settings, themes, layouts). -->

## Checklist

- [ ] PR title follows Conventional Commits (`feat(scope): …`, `fix: …`)
- [ ] `cargo fmt`, `cargo clippy -- -D warnings` and `cargo test` pass locally
- [ ] Tests added or updated for new logic
- [ ] Docs updated (README / docs/ / DECISIONS.md) if behavior or setup changed
- [ ] **Safety:** no hooks, injection, process access or graphics hooks (docs/SAFETY.md)
- [ ] **Privacy:** no key names or typed text in logs, files or errors
- [ ] `unsafe` only in input-core's Win32 module, each block with a `// SAFETY:` comment
