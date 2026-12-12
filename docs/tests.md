---
status: under way
code: [scripts/check.sh, crates/model/src/tests/operations.rs, crates/model/src/tests/unsampled.txt, apps/skraft/src/guide_coverage.rs, guide/undocumented.txt, apps/skraft/src/kit/guard.rs, crates/i18n/src/tests.rs, crates/kernel/tests/kernel/solidcore_quirks.rs]
---

# Tests

`cargo nextest run --workspace` is the whole suite (`cargo test --workspace` runs the same
tests, more slowly). A crate's unit tests sit in its `src/` (a `tests/` module when they need the
crate's inside), its tests through the public API in its `tests/` folder, one binary per crate
(`tests/<crate>/main.rs` and its modules: each binary links the whole kernel).

## Running them

- **While working**: the tests of the topic only, by name — `cargo nextest run --workspace
  stretch` (always `--workspace`: `-p` rebuilds SolidCore, [Crates](README.md)). When they
  are in an integration binary (`crates/model/tests`, `crates/kernel/tests`), name it too —
  `cargo nextest run --workspace --test model stretch`: only that binary is built, not every
  crate above the one changed. Unit tests have no such selector short of `-p`: the name alone.
- **Before a merge**: `scripts/check.sh`, once, on the tree that lands on `main` — the
  branch's when `main` has not moved since the branch left it (the script says when it has),
  else the merge's, before pushing. It runs what the diff from the branch's base calls for:

  | The diff touches | Runs | Takes (warm cache) |
  |---|---|---|
  | `docs/`, `.claude/`, `.github/`, `scripts/`, `*.md` at the root, only | nothing | 0 s |
  | `guide/` too | the guide's tests (its binary, `guide_coverage`), the translations left to lag | 5 to 10 s |
  | anything else | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, the whole suite | 15 s to 2 min, the build's |

  A clean tree checked is noted in the repository's git folder (`skraft-checked`, shared by the
  worktrees) and not checked again: the `merge --no-ff` of a branch checked lands the same
  tree. `--full` runs everything whatever the diff; `--release`, before a version's tag, holds
  the guide's translations too ([User guide](guide.md#translations)) and checks that the web's
  crates (`skraft`, `skraft-kernel-worker`, `skraft-packing-worker`) compile for wasm, since the tag publishes the web
  app: code gated on the target escapes every other check.

  The merge's tree is checked where the build cache is warm: the main worktree when it is on
  `main`, else a worktree on `main` made with the cache (`scripts/new-worktree.sh merge-main
  main`, removed, `main` kept, by `scripts/drop-worktree.sh merge-main`) — never a bare `git
  worktree add`, which builds everything again (several minutes).
- **On a pull request**: every check, in CI (`.github/workflows/checks.yml`), the guide's
  translations left to lag.

nextest runs every test in a process of its own, all side by side, where `cargo test` runs the
binaries one after another: the suite takes the time of its CPU over the cores, not the sum of
its binaries. A test over 2 s is flagged `SLOW` (`.config/nextest.toml`): split it — the stretch
fuzz shares its cases among 8 tests — or make it lighter. No doctests (`doctest = false` in each
crate): a doc example is not run; a test that has no test is turned off (`test = false`), an
empty binary costing its build all the same.

**Why** checks scoped by the diff: the tests run in 12 s, but a merge took tens of minutes
when every one also built everything again, and translated the guide and made its images again
for a change that touched neither. A finer scope (the crates changed and those using them)
would save seconds of the 12, the build being due anyway: not worth a missed test.

**Why** nextest: on 2026-11-30, 1150 tests ran in 54 s under `cargo test` (31 binaries in
turn, doctests compiled for none), in 14 s under nextest. The build after a change is the rest
(12 to 16 s), the whole tree's when the cache is cold (`main` moved: 1 to 2.5 min).

**Why** `--test` while working: a name filter runs fewer tests, but every test binary is built
first, and the build is the time. Measured on 2026-12-12, warm, after touching
`crates/model/src/lib.rs`: the filter alone 27 to 29 s (model, tools, the app's lib, control,
guide, mcp built again), `--test model` 6 s (model only); `--lib`, every library's unit tests,
saves 2 to 5 s only, every crate above the change being built all the same. `--workspace
--test` keeps the features unified as usual: the dependencies are not built again.

**Why** inventories besides the tests: counting what tests name says little here — nearly every
operation and protocol method is already named in some test. What holds is a list of what
must be covered, read from the code, checked by a test against what is covered.

## Inventories

An inventory test reads a closed list from the code and fails on any item neither covered nor
listed in its waiting list. A waiting list **only goes down**: an item covered must leave it
(the test says so), a new item comes with its coverage, or joins the list visibly in its diff.

| What | Covered when | Waiting list | Test |
|---|---|---|---|
| Commands of the menus | quoted in a page of the guide | `guide/undocumented.txt` | `apps/skraft/src/guide_coverage.rs` ([User guide](guide.md#coverage)) |
| Tools | their page follows the template | `guide/tools.txt` (`waiting`) | `apps/skraft/src/guide_coverage.rs` ([User guide](guide.md#tool-pages)) |
| Variants of `Operation` | their sample passes the checks below | `crates/model/src/tests/unsampled.txt` | `crates/model/src/tests/operations.rs` |
| Raw egui buttons outside `kit/` | none left | ceilings per file | `apps/skraft/src/kit/guard.rs` ([Interface](ui/interface.md#widgets)) |
| Catalog keys | the same keys in every catalog | — | `crates/i18n/src/tests.rs` |

## Samples

Every variant of `Operation` has, or waits for, a **sample**: a small document built through
`History`, and the operation to apply to it. Each sample passes the same checks:

- the operation comes back equal from its JSON (the journal's form);
- applied, it changes the document (a sample that changes nothing shows nothing);
- the document comes back equal from its file, and gives the same bytes saved twice
  ([File format](io/file-format.md));
- undo brings back the state and the revision before, redo those after
  ([Undo / redo](model/undo.md)).

The variants are read from the enum's source, a sample's variant from its JSON: no list to keep
by hand. A sample is the plainest case of its operation; its behaviour stays tested in the
topic's own tests.

## SolidCore's quirks

The kernel's known bugs are reproduced on SolidCore alone in
`crates/kernel/tests/kernel/solidcore_quirks.rs`, each test asserting the bug is still there: run
first on an upgrade ([Crates](README.md#toolchain-and-dependencies)).
