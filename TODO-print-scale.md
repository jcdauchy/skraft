# Left to do on `feature/print-scale`

State on 2026-12-13. Delete this file before merging into `main`.

## Done

- Build without warnings, the topic's tests passing, the guide page's scenario played and its
  images checked, a sample PDF checked by eye.

## To do

- Try « Imprimer » and « Exporter en PDF » from the app: neither was exercised.
- Run the whole suite and clippy: only the topic's tests were run.
- Run the topic's tests again: a temporary test hook was removed, and the code formatted,
  after their last run.
- Before a version's tag: translate the guide page into English (`/translate-guide en`).

## Before merging

- `scripts/check.sh` on the tree that lands on `main`, with `NEXTEST_TEST_THREADS=1` on the
  Windows machine until `feature/render-tests` is in. It will report
  `paneling::tests::rounds_are_offset_as_their_neighbours`, which already fails on `main`.
- Open the PR against `jcdauchy/skraft`, not the original repository.
