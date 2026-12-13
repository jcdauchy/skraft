# Left to do on `feature/tenon-mortise`

State on 2026-12-13. Delete this file before merging into `main`.

## Done

- Whole suite on this code, the rendering tests one at a time: 1457 passed. Four failures:
  three panel tests that are not from this branch (two fail only in parallel, fixed on
  `feature/render-tests`), and three unused catalog keys, removed since (the catalog tests
  run again and pass).

## To do

- Run clippy (not run on this branch since it was split from the whole joinery work).
- Play the guide's scenarios (`cargo run --bin skraft-guide -- check`) and make its images
  again (`scripts/guide-shots.sh`): they were made with all the joinery tools present.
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
