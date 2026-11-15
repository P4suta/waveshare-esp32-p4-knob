# Hardware and protocol

## Model boundary

The [saved overview](upstream/knob/README.md) identifies an ESP32-P4NRW32X with 32 MB of flash and 32 MB of pseudo-static RAM.
The board carries a 1.75-inch 466 × 466 AMOLED panel with a CO5300 controller and a CST9217 capacitive controller.
The panel uses the Display Serial Interface (DSI) of the Mobile Industry Processor Interface (MIPI) alliance.
The overview also lists an ESP32 coprocessor, an AXP2101 power management unit, a PCF85063 clock, and a QMI8658 motion sensor.
Audio uses an ES8389 codec, an ES7210 microphone converter, and an NS4150B amplifier on the adapter board.
The controls are rotary direction switches and a vibration motor behind a DRV8837 driver.
The [product documentation](https://docs.waveshare.com/ESP32-P4-Knob-Touch-AMOLED-1.75X) covers the `1.75S`, `1.75S-EN`, `1.75B`, and `1.75B-EN` variants.
The `1.75S` and `1.75B` variants include a 3.7 V 800 mAh battery on a PH1.25 header, and the EN variants include none.
The [saved board notes](upstream/boards/docs/BOARDS.md) say the publisher compared the pins with a product schematic that it doesn't publish.
Every pin, polarity, and timing in this reference comes from publisher source code or documentation.

## Chip revision and memory

In the saved overview, the publisher asks Arduino users to select a chip variant of revision 3.00 or newer.
The [saved wireless build record](upstream/knob/examples/arduino/libraries/KnobWireless/NOTICE) builds for revision 3.1 or newer through `CONFIG_ESP32P4_REV_MIN_FULL=301`.
No source states the exact revision of delivered units, so the firmware accepts revision 3.0 and newer.
The [saved board defaults](upstream/boards/boards/esp32_p4_knob_touch_amoled_1_75/sdkconfig.defaults.board) select `QIO` flash at 32 MB and `HEX` mode memory at 200 MHz.
The same file lowers the bootloader log level because the `QIO` bootloader otherwise exceeds the space before the partition table at `0x8000`.

## Pin ownership

The [saved pin configuration](upstream/knob/examples/arduino/libraries/board_config/pin_config.h) and the [saved peripheral definition](upstream/boards/boards/esp32_p4_knob_touch_amoled_1_75/board_peripherals.yaml) agree on every assignment below except the `PWR` key level.
The shared I2C bus uses GPIO7 for `SDA` and GPIO8 for `SCL` with internal pull-ups.
The audio I2S port uses GPIO13 for `MCLK`, GPIO12 for `BCLK`, GPIO10 for `WS`, GPIO9 for `DOUT`, and GPIO11 for `DIN`.
GPIO53 enables the amplifier at a high level.
GPIO20 reads the clockwise knob switch, and GPIO21 reads the counterclockwise knob switch.
GPIO22 and GPIO23 drive `IN1` and `IN2` of the motor driver.
GPIO35 reads the `BOOT` key, which pulls its pin low.
GPIO2 reads the `PWR` key.
GPIO3 carries the clock interrupt, and GPIO4 and GPIO5 carry the two motion sensor interrupts.
GPIO29 resets the panel at a low level.
GPIO27 resets the capacitive controller at a low level, and GPIO26 carries its active-low interrupt.
The card slot uses GPIO43 for `CLK`, GPIO44 for `CMD`, and GPIO39 through GPIO42 for the four data lines.
The [saved transport configuration](upstream/knob/examples/esp-idf/common/knob_wireless/sdkconfig.defaults.wireless) assigns the coprocessor link to GPIO18 for `CLK`, GPIO19 for `CMD`, and GPIO14 through GPIO17 for the four data lines.
GPIO54 enables the coprocessor at a high level, and GPIO6 drives its boot strap.
The product documentation assigns GPIO37 to console output and GPIO38 to console input.
The board crate's reserved-pin inventory rejects duplicate assignments at compile time.

## The `PWR` key level

The saved pin configuration defines the active level as 1 and notes that the switch reaches the pin through a BSS138 inverter.
The product documentation states that GPIO2 reads high while a finger holds the key and low after release.
The saved peripheral definition instead declares the key as an active-low input with a pull-up.
The [saved side key example](upstream/knob/examples/esp-idf/02_buttons/main/main.c) also counts a press at the low level for both keys.
The firmware follows the pin configuration and the documentation, and it keeps the level in one board constant.
The product documentation also connects the key to the power-on input of the AXP2101.
A measurement on the delivered unit decides the constant.
The key decoder takes its first sample as the resting level, so a wrong constant moves the key's action from the press to the release.

## Side key timing

The saved side key example reads both keys every 10 ms and accepts a level after it holds for 30 ms.
No saved source states how long the keys bounce.

## Bus devices

The product documentation lists 7-bit addresses on the shared bus.
The CST9217 answers at `0x5A`, the ES8389 at `0x10`, the ES7210 at `0x40`, the AXP2101 at `0x34`, the PCF85063 at `0x51`, and the QMI8658 at `0x6B`.
The [saved motion sensor example](upstream/knob/examples/esp-idf/10_qmi8658/main/main.c) also probes `0x6A` and expects the identity value `0x05`.
The [saved device definition](upstream/boards/boards/esp32_p4_knob_touch_amoled_1_75/board_devices.yaml) writes three of those addresses in 8-bit form as `0xB4`, `0x20`, and `0x80`.
The [saved power example](upstream/knob/examples/esp-idf/05_axp2101/main/main.c) runs the bus at 400 kHz and reads status, converter, and battery percentage registers without writing any register.
The [saved clock example](upstream/knob/examples/esp-idf/09_rtc/main/main.c) runs the bus at 100 kHz.
One bus owner task serializes every transaction.

## Display link

The saved device definition configures one data lane at 480 Mbit/s and a pixel clock of 16 MHz.
The horizontal timing has 466 active pixels, a back porch of 32, a pulse of 4, and a front porch of 32.
The vertical timing has 466 active lines, a back porch of 12, a pulse of 4, and a front porch of 18.
The pixel format is RGB565 in little-endian byte order, and the publisher allocates three frame buffers.
Regulator channel 3 supplies the interface at 2500 mV.
The saved peripheral definition and the saved display bring-up give zero as the reference clock source, which lets the framework choose the source for the chip revision.
The firmware does the same, because the framework stops the program when a source doesn't exist on revision 3.
The panel has no backlight pin.
The [saved board helper](upstream/knob/examples/esp-idf/common/knob_board/knob_board.c) sets brightness by sending command `0x51` with one byte through the panel command channel while the panel streams.
The [saved display bring-up](upstream/knob/examples/arduino/libraries/board_display/src/board_display.cpp) repeats the same lane rate and timing.

## Capacitive controller

The saved display bring-up holds the reset line low for 10 ms and then high for 50 ms.
It then writes the bytes `D1 01 D1 01` to enter command mode.
Each read writes the bytes `D0 00` and then reads 10 bytes.
A report carries a contact when byte 6 equals `0xAB`, the low seven bits of byte 5 are nonzero, and the low four bits of byte 0 equal `0x06`.
The horizontal position is byte 1 shifted left by four bits plus the high four bits of byte 3.
The vertical position is byte 2 shifted left by four bits plus the low four bits of byte 3.
The bring-up subtracts each position from 465, and the saved device definition mirrors both axes in the same way.

## Knob

The saved peripheral definition describes two independent direction switches with internal pull-ups.
Turning clockwise pulls GPIO20 low, and turning counterclockwise pulls GPIO21 low, with one pulse per detent.
The product documentation states that the knob isn't a quadrature encoder and that it detects rotation alone.
The [saved knob service](upstream/knob/examples/factory/components/app_services/knob_service.c) records the publisher's measurements.
A detent holds its switch closed for 5 ms or more, and detents are at least 12 ms apart.
Contact bounce and the brief closure of the opposite switch at release last well under 1 ms.
The publisher accepts a level after it holds for 2 ms and counts a detent once, when its switch first holds low.
No source states the number of detents per revolution.

## Vibration motor

The [saved vibration service](upstream/knob/examples/factory/components/app_services/haptic_service.c) drives `IN1` high with `IN2` low to spin the motor.
Both lines low let the motor coast, and both lines high brake it through the low sides of the driver.
For each detent, the publisher spins the motor for 22, 35, or 50 ms and then brakes it for 12, 15, or 18 ms.
The motor needs about 30 ms to spin up, and the [saved limits](upstream/knob/examples/factory/components/app_services/include/haptic_service.h) cap one pulse at 500 ms.
The same service reports that a spinning motor disturbs the board enough to make both system timer counters jump back by seconds.
The operating system tick then waits for a time that's seconds away, and the interrupt watchdog resets the chip after 800 ms.
The publisher runs a 500 µs timer while the motor spins and for 200 ms afterward, and that timer restores any counter that moved backward.
The firmware must apply an equivalent guard, and time-based decisions must tolerate a timestamp that moves backward.

## Coprocessor link

The product documentation names the coprocessor as an ESP32-D0WD-V3 with 2 MB of flash.
It provides 2.4 GHz Wi-Fi in the b, g, and n modes, Classic Bluetooth, and Bluetooth Low Energy (BLE) 4.2.
The saved transport configuration selects the `esp-extconn` component with both radios over the Secure Digital Input Output (SDIO) bus on slot 1.
It sets `CONFIG_ESP_HOST_WIFI_ENABLED=y` and `CONFIG_ESP_WIFI_CONTROLLER_TARGET="esp32"`.
The [saved boot sequence](upstream/knob/examples/factory/components/esp-extconn/src/ext_boot.c) drives the boot strap low and toggles the enable line in 30 ms steps.
It claims regulator channel 4 as the bus supply, starts the 4-bit bus at high speed, writes the radio firmware into coprocessor memory, and starts that firmware.
The download repeats at every boot.
The saved wireless build record states that the publisher's archive enables scanning over BLE and audio streaming over Classic Bluetooth.
The saved device definition labels the coprocessor as an ESP32-C6, which contradicts the transport configuration and the documentation.

## Storage and power

The card slot uses slot 0 with a 4-bit bus at high speed.
Regulator channel 4 supplies the card signals and the coprocessor link together.
The saved device definition leaves the channel unclaimed for the card and requires the app to claim it first, for example by starting the wireless link.
The saved board helper claims channel 4 itself when the card runs without the wireless link.
The firmware gives the channel and the bus host one owner, and the card and the radio both borrow from that owner.

## Console and flashing

The product documentation states that one plug orientation connects a CH343P bridge to the console pins.
The other orientation connects the high-speed USB 2.0 port of the ESP32-P4.
Flipping the plug powers the board up again, so the console and the USB device port never work at the same time.
The [saved flashing instructions](upstream/knob/firmware/README.md) write the factory image at `0x0` in `DIO` mode at 80 MHz for 32 MB of flash, with a 921600 baud link.

## Physical acceptance

Published pin assignments, register values, signal polarity, and control sequences are software requirements before device delivery.
Missing host tests for startup, cancellation, or power sequencing remain software verification work.
Model those interfaces and exercise the production control paths before the device arrives.
After device connection, limit agent work to operations and observations available through the connected interfaces.
Keep a physical claim open until the acceptance record supplies the measurement.
