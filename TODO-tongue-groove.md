# Left to do on `feature/tongue-groove`

State on 2026-12-13. Delete this file before merging into `main`.

## Done

- Same code as the whole joinery work, which was reported checked when written (1488 tests
  passing, one panel failure also on `main`, clippy and format clean); not run again since.
- Also holds the message telling the gap between parts that do not touch.

## To do

- Run the whole suite and clippy on this branch as it is pushed.
- Play the guide's scenarios, check the images.
- Try the tool in the app.

## Chain

Merge into `main` in this order: `tenon-mortise`, `loose-tenons`, `peg`, `tongue-groove`.
A later branch holds the earlier ones. After a change to one of them, merge it into the next
(`scripts/update-features.ps1`, a local script, does it).

## Before merging

- `scripts/check.sh` on the tree that lands on `main`, with `NEXTEST_TEST_THREADS=1` on the
  Windows machine until `feature/render-tests` is in. It will report
  `paneling::tests::rounds_are_offset_as_their_neighbours`, which already fails on `main`.
- Open the PR against `jcdauchy/skraft`, not the original repository.
