---
date: 2026-12-01
---

# Mutate the core lines that changed since the last full campaign

## Status

Accepted.

## Context

Every core mutant takes 60 containers and about 2 hours, and each core edit refuses the mutation receipt.

## Decision

The inventory names the commit of the last full campaign.
`just mutations` tests the mutants of the core diff since that commit in one container and refuses untracked core sources.
`just campaign` tests every mutant from a committed tree and records the commit.
`check-assurance` accepts a campaign receipt of that commit, from the history, over the inventory of that commit.

## Alternatives

A campaign per edit costs two hours.
One fixed file misses the changed code.
A receipt outside the gate leaves changes untested.

## Consequences

An edit of tests alone selects no mutant until the next campaign.
The gate trusts the clean tree of the campaign run.

## Confirmation

The `xtask` tests pin both commands and refuse a campaign of another commit.
A diff that outgrows one container, or a release, starts a campaign.
