---
date: 2026-12-01
---

# Run the fast gate on hosted runners and the heavy suites on local machines

## Status

Accepted.

## Context

The public repository needs a check that a pull request can't skip.
Firmware images need the framework toolchain, the bounded suites need Docker, and the full mutation campaign takes over two hours.
Each bounded suite records a receipt, which `check-assurance` compares with the present sources without Docker.

## Decision

One hosted workflow runs `just check`, `just dependencies`, and `just check-assurance` on a pull request, the merge queue, and a manual start.
Firmware images, their lint, and the bounded suites run on local machines through `just`.
A campaign runs on `main` after a merge, because a squash merge leaves the commits of a branch outside `main`.

## Alternatives

The removed candidate workflow built every firmware variant for up to 120 minutes at each start.
Hosted bounded suites would repeat local receipts on smaller runners.

## Consequences

A broken firmware build shows on a local machine alone.
A core change passes the hosted check only with fresh local receipts.

## Confirmation

The first hosted run on `main` passes.
Reconsider when a contributor without the local toolchain sends changes.
