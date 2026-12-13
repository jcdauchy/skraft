# Left to do on `feature/render-tests`

State on 2026-12-13. Delete this file before merging into `main`.

## Done

- Rendering tests share one graphics device. They froze 1 run in 4 before; 30 parallel runs
  in a row went to the end after. Clippy clean and the whole suite run for that commit.

## To do

- **The last commit (previewed-panel tests take turns) is only formatted: not built, tested
  nor linted.** Run `cargo test --workspace` several times and
  `cargo clippy --workspace --all-targets -- -D warnings`.
- Nothing was tried with `cargo nextest` (not installed on that machine).
- Once merged: the local rule `.claude/rules/tests-one-at-a-time.md` can be removed.

## Before merging

- `scripts/check.sh` on the tree that lands on `main`, with `NEXTEST_TEST_THREADS=1` on the
  Windows machine until `feature/render-tests` is in. It will report
  `paneling::tests::rounds_are_offset_as_their_neighbours`, which already fails on `main`.
- Open the PR against `jcdauchy/skraft`, not the original repository.
