# Preserved source catalog

The [source inventory](sources.toml) lists every saved file with its publisher address, license, and digest.
Files from the publisher's example repository live under [upstream/knob](upstream/knob) at commit `7671170de4f5fe04ae9c9a9273f6b6119eb7fb0b`.
Files from the publisher's board definition repository live under [upstream/boards](upstream/boards) at commit `0740b975b0fa5c9706b2f898856673be9298c2a6`.
Both repositories use the Apache License 2.0, and each saved tree includes its license text.
The publisher's documentation site states no reuse license, so the inventory cites its pages without saved bytes.

The pin configuration, the peripheral and device definitions, and the transport configuration establish pin ownership.
The knob and vibration services establish switch timing and motor control.
The side key example establishes how long a key level has to hold.
The display bring-up and the board helper establish panel timing, brightness control, and the capacitive controller protocol.
The boot sequence establishes how the coprocessor starts.
The power, clock, and motion sensor examples establish bus addresses and bus speeds.
