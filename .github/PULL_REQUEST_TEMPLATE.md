## What this changes

<!-- One change per pull request. Link the issue if there is one. -->

## How I verified it

<!-- Commands you ran, what you checked by hand, screenshots for UI changes (from the demo backend). -->

## How I used AI

<!-- Which AI tools you used and what for, or "None". AI must not write the change or this description for you. See CONTRIBUTING.md. -->

## Checklist

- [ ] `cargo fmt --all -- --check`, clippy and `cargo test --workspace` pass in `core/`
- [ ] `npx tsc -b` and `npx oxlint src` pass in `ui/`
- [ ] New UI text has an entry in every file in `ui/src/app/locales/`
- [ ] `CHANGELOG.md` has a line under `Unreleased`, if this is user-visible
