# Releasing

This repository first held the Python version of outside_guard. Before the Rust version replaces it, keep the Python version under a `v0.1` tag. Do this once, before anything else:

0. Tag the last commit that still has the Python version, push the tag, then replace the contents with this Rust version:
   ```
   git tag -a v0.1 -m "Python version" <hash of the last Python commit>
   git push origin v0.1
   # replace the repository contents with the Rust version, commit, push
   ```
   Then continue with step 1 and release the Rust version as `v1.0.0`.

Releases are built by GitHub Actions when a tag starting with `v` is pushed (`.github/workflows/release.yml`). Pushing `v0.1` starts nothing, because the workflow file does not exist at the Python commit.

1. Update `version` in `Cargo.toml` (this release: `1.0.0`), run `cargo build` so `Cargo.lock` follows, and commit both.
2. Run the checks locally on macOS or Linux: `cargo test` and `cargo clippy --all-targets` (the shared self-test is built on macOS and Linux only; it runs all 519 self-test items, the same as `outside_guard --selftest`).
3. Tag and push: `git tag v1.0.0 && git push origin v1.0.0`.
4. The workflow runs the tests on Linux and macOS, builds the four binaries, and creates the GitHub Release with them attached:

   | File | Platform |
   |---|---|
   | `outside_guard-macos-arm64` | macOS, Apple silicon |
   | `outside_guard-macos-x86_64` | macOS, Intel |
   | `outside_guard-linux-x86_64` | Linux, x86_64 (static, musl) |
   | `outside_guard-windows-x86_64.exe` | Windows, x86_64 (download only; hook setup is not supported on Windows, see the README) |

5. Open the Release page and check that the four files are attached. If a job failed, fix it and push a new tag; do not edit a published tag.

The install one-liners in the README use `releases/latest/download/<file name>`, so the file names above must not change.
