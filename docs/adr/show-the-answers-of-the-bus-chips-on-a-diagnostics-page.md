---
date: 2026-11-16
---

# Show the answers of the bus chips on a diagnostics page

## Status

Proposed.

## Context

The first device session has to infer whether the power manager, the motion sensor, and the real-time clock answer.
A real accelerometer changes its low bits on every reading, so a page of live answers could draw a frame on every reading.

## Decision

A `Bus` page under `Device` and `Diagnostics` shows, for each chip, no answer, another identity with its byte, or the raw values.
The bus task passes new answers at most once in each power period, and the core task draws them only while the page shows.
The clock shows the oscillator flag and the free byte of its reading at the start and after each written host time.

## Alternatives

A verdict such as `OK` per chip would hide the byte that the session needs to compare with the data sheet.

## Consequences

The page lags a reading by up to two seconds.
The other records keep their diagnostics deferred until their own pages.

## Confirmation

Runtime cases of each answer and of the frames under the layer view and under the page.
