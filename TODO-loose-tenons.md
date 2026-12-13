# Left to do on `feature/loose-tenons`

State on 2026-12-13. Delete this file before merging into `main`.

## Done

- Whole suite, one test at a time: 1467 passed, the only failure the panel test already on
  `main`.

## To do

- Run clippy (not run on this branch).
- Play the guide's scenarios and make its images again: they were made with the later
  joinery tools present.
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
