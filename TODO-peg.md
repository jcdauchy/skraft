# Left to do on `feature/peg`

State on 2026-12-13. Delete this file before merging into `main`.

## Done

- Same code as the joinery work before tongue and groove, merged earlier into
  `build-windows`.

## To do

- **Not built nor tested as this branch.** Run the whole suite and clippy.
- Play the guide's scenarios and make its images again: check they match the tools present.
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
