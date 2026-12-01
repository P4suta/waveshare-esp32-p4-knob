---
date: 2026-11-30
---

# Show the simulator in a browser through a loopback server

## Status

Accepted.

## Context

A full flash write over the bridge takes about 8 minutes and replaces the factory firmware of the delivered device.
The simulator runs the production tasks on the Mac, and its bench keeps the task future on one stack frame.
The workspace forbids `unsafe` and leaked memory, and a new crate would change a lockfile that the bounded receipts cover.

## Decision

The native simulator serves a page over `std::net` on a loopback address, and its loop polls the server once per update.
The page sends input lines, and the server answers with the output lines and the image of the last frame.
The server refuses another host name and an input without its own header.

## Alternatives

A static page in WebAssembly would need the bench state to outlive each call, which takes `unsafe`, a leak, or a new crate.

## Consequences

The browser needs the simulator running on the same Mac.

## Confirmation

Server tests over a socket, the black and white gate of the page, and a browser session that turns, taps, and swipes.
