# Contributing to rustedMemory

rustedMemory is a Rust workspace. I accept contributions that follow the workspace rules in RULES.md and the safety model in docs/safety-model.md.

## Before you contribute

Read RULES.md first. It covers the project identity, core principle, non-negotiable safety rules, code style, build and test process, branch and push conventions, commit conventions, and license.

## Setting up

Clone the repository:

```sh
git clone https://github.com/bitzzzdev/rustedMemory.git
cd rustedMemory
```

The workspace uses Rust edition 2024 with rust-version 1.82. Build and test with Cargo:

```sh
cargo build
cargo test
```

All builds, installs, tests, type checks, lint checks, and runtime checks run in GitHub Actions on the dev branch, never locally. Do not rely on a local build as verification evidence.

## Making changes

1. Create a branch from `dev`.
2. Make one logical change per commit.
3. Write a context-rich commit message: Why, Changes, Decisions, Gotchas, Verified, Status, Next, Refs.
4. No emoji, no em dashes, no AI filler.
5. Push to `dev` first. Routine pushes to dev are pre-authorized (push GitHub first, mirror to GitLab after GitHub Actions passes).
6. Monitor GitHub Actions for the exact SHA after every push and repair failures until checks pass.
7. Only push to a production branch when explicitly authorized and required CI passes for the exact commit.

## Safety

Never automatically terminate applications, never use SIGSTOP or SIGKILL as an optimization mechanism, never freeze an entire process tree for an inactive window, and never impose aggressive memory limits by default. Every change must preserve these rules.

## Tests

Add regression tests for defects. Every defect fix needs a test that fails before the fix and passes after it. Do not remove a failing feature or test merely to make the build pass.

## License

DPCL-1.0. Contributions remain subject to their respective ownership rights, but any distribution containing the original software remains subject to DPCL-1.0.
