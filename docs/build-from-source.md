# Build rustedMemory from source

## Required tools

- Rust toolchain (edition 2024, rust-version 1.82 or newer)
- `cargo` and `rustc`

## Build steps

Clone the repository:

```sh
git clone https://github.com/bitzzzdev/rustedMemory.git
cd rustedMemory
```

Build the workspace:

```sh
cargo build --release
```

This produces the `rmd` daemon binary and the `rm` CLI client under `target/release/`.

## Verify the build

Run the test suite:

```sh
cargo test
```

Check formatting:

```sh
cargo fmt --check
```

Run clippy with warnings denied:

```sh
cargo clippy --all-targets -- -D warnings
```

All checks must pass. CI runs these same checks on GitHub Actions for every push to the dev branch.

## Run the daemon

After building, start the daemon:

```sh
./target/release/rmd --config config/default.toml
```

In another terminal, query its state:

```sh
./target/release/rm status
```

## Report build failures

Open an issue on GitHub at https://github.com/bitzzzdev/rustedMemory/issues. Include the cargo version, target triple, and the full error output.
