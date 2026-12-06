# Contributing to inputviz

Thanks for helping! This is a small two-person project, so the process is
light, but `main` is protected and always releasable.

## Branching

- **Never push directly to `main`.** All changes go through a pull request.
- Branch off the latest `main`:
  - `feat/<short-name>`: new features (`feat/mouse-sectors`)
  - `fix/<short-name>`: bug fixes (`fix/numlock-fake-shift`)
  - `docs/<short-name>`: documentation only
  - `chore/<short-name>`, `ci/<short-name>`, `refactor/<short-name>`,
    `theme/<name>` (theme submissions) are fine too.
- Keep branches short-lived; rebase on `main` if it moves.
- PRs need **one approving review** from the other maintainer and a green CI.
  Squash-merge is the default; the PR title becomes the commit message.

## Commit messages

We use [Conventional Commits](https://www.conventionalcommits.org/):

```
feat(overlay): light sectors in the direction of mouse motion
fix(input-core): ignore fake shift around arrows when NumLock is on
docs: explain OBS Browser Source settings
```

Types: `feat`, `fix`, `docs`, `refactor`, `test`, `ci`, `chore`, `perf`,
`style`. Scopes are the crate or area: `input-core`, `server`, `app`,
`shared`, `overlay`, `settings`, `themes`, `layouts`. Release notes are
generated from these, so write them for users.

## Running checks locally

CI runs exactly these (on `windows-latest`):

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd web && npm ci && npm run typecheck
./scripts/check-forbidden-apis.sh   # anti-cheat rule check (bash)
```

On macOS/Linux, everything except the Windows Raw Input code builds and
tests normally. Use `cargo run -p inputviz -- --simulate` to work on the web
pages without Windows. To check that Windows-only code compiles from
Linux/macOS:

```bash
rustup target add x86_64-pc-windows-gnu
cargo clippy --workspace --all-targets --target x86_64-pc-windows-gnu -- -D warnings
```

Manual tests that need real hardware or OBS are listed in
[docs/TESTING.md](docs/TESTING.md). Tick the relevant ones in your PR.

## Code rules

- `#![forbid(unsafe_code)]` everywhere, except the Win32 FFI module in
  `input-core`, where every `unsafe` block has a `// SAFETY:` comment.
- **Anti-cheat rules are non-negotiable** (see [docs/SAFETY.md](docs/SAFETY.md)):
  no hooks, no injection, no touching other processes, no graphics API hooks.
  PRs that add any of these will be closed.
- **Never log key names, typed text or input contents.** Counts and timings
  are fine.
- Prefer small PRs with tests. Pure logic (mapping tables, math, schema
  validation) must have unit tests.

## Pull request checklist

The PR template has the checklist. In short: CI is green, tests were added,
docs were updated, the safety rules were followed, and manual tests were run
where relevant.

## Adding a theme

1. Copy an existing file in `assets/themes/` to `assets/themes/<your-theme>.json`.
2. Edit colors, fonts and shape. The schema is in
   [docs/THEMES.md](docs/THEMES.md) (JSON Schema file for editor
   autocompletion: `assets/themes/theme.schema.json`, from Milestone 3).
3. Fonts must be OFL or similarly permissive. Put them in `assets/fonts/`
   **with their license file**. Never use a game's official fonts, logos or
   art.
4. Run `cargo test` (built-in themes are validated by a test) and check it in
   the settings preview.
5. Open a PR from `theme/<your-theme>`, with a screenshot.

## Adding a keyboard layout

1. Add `assets/layouts/<name>.json` following [docs/LAYOUTS.md](docs/LAYOUTS.md).
   Key ids must be the standard ids (`KeyW`, `ShiftLeft`, …) listed there.
2. Run `cargo test` (built-in layouts are validated by a test).
3. Screenshot it at scale 100% and 200% in the PR.

## One-time repository setup (maintainers)

Enable branch protection on `main` (GitHub → Settings → Branches → Add rule,
or Rulesets):

- Require a pull request before merging, with **1 approval**
- Require status checks to pass: `rust (windows-latest)` and `web`
- Require branches to be up to date before merging
- Block force pushes and deletions
- Optionally: require linear history, and include administrators

Add the second maintainer under Settings → Collaborators, and put both
GitHub usernames in `.github/CODEOWNERS`.
