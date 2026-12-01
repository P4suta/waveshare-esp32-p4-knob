---
date: 2026-11-20
---

# Hash the packages that a bounded suite builds into its receipt

## Status

Accepted.

## Context

`check-assurance` compares each receipt with the checkout from files alone.
A set that misses a compiled file accepts a stale pass, and a wider set refuses passes after unrelated edits.

## Decision

A suite covers the manifest, the build script, and the `src` Rust files of each package that it builds, path dependencies included.
Mutations add every core test, the interpreter its named tests, and fuzzing its named targets.
A registry dependency adds the lockfile of its workspace.
The digest frames each path and each file with its length and sorts the paths by bytes.

## Alternatives

Every tracked file would make each commit refuse every receipt.
The named files alone miss the code under test.
`git ls-files` needs Git and skips untracked sources that Cargo compiles.

## Consequences

Any core change refuses the mutation receipt, which the recorded pass kept after a settings change.
Changes of the Dockerfile, the workspace manifest, the toolchain file, and the `xtask` commands keep every receipt.

## Confirmation

The receipt tests of `xtask` pin each covered set.
A dependency of the core reopens this choice.
