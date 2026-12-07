# AGENTS.md

Hard rules for humans and coding agents in this repo.

- Never build, test or run emulators or simulators on a developer's machine. GitHub Actions compiles and tests everything. Commit, push to `master`, and read the results with `gh run`.
- The main branch is `master`.
- Commit small changes with a short conventional message. No attribution lines.
- Comments are 1-2 lines and state a non-obvious constraint.
- Docs read like a competent human wrote them: direct, concrete, no marketing filler.
- Dead code is deleted. No speculative abstractions.
- Every behaviour change needs a test. A test is seen to fail once before it counts.
- An operation resolves exactly once: success, a coded failure, or a cancel. It never hangs.
- Status claims in README and docs must match what CI runs. A claim with no passing run is unverified.
- One purchase runs at a time. A second call while one runs fails with `ERR_PURCHASES_IN_PROGRESS`, and queries still answer.
- A purchase resolves once. `cancel()` and a timeout free the gate; a late store answer for an earlier call is dropped.
- Error codes are public API. Keep the `ERR_PURCHASES_*` strings stable in Rust and TSX, and keep their messages in step.
- Entitlements come from the store and are authoritative. Never derive ownership from a local receipt or a cached flag.
- Tests and the demo use `FakeBackend` or `memoryBackend`; no test contacts a real store.

## Releasing

Add a `## [X.Y.Z] - YYYY-MM-DD` entry at the top of `CHANGELOG.md` and push to `master`. The Changelog Release workflow bumps the versions, tags `vX.Y.Z`, creates the GitHub release with that entry as its notes and publishes to crates.io. Do not bump versions or push tags by hand. A crates.io version cannot be replaced, so CI must be green before the entry lands. To finish a release that stopped halfway: `gh workflow run changelog-release.yml`, or `gh workflow run publish.yml -f tag=vX.Y.Z` for an older tag.
