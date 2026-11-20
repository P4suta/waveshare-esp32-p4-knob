# Part facts and their sources

This reference restates, part by part, the pins, addresses, registers, timings, and limits that the other references use.
Each fact names the record of its source.
A sentence names its source by a link or by the name of a source that this reference links earlier.
A sentence that names no source shares the source of the sentence before it.
A link to a saved file names the record of the [source inventory](sources.toml) whose `local_file` is that path.
A link to a publisher address names the record with that `url`.
That record lies in the source inventory or the [private copy manifest](private-copies.toml).
The manifest keeps the digest and the private path of each source whose terms keep its bytes out of the repository.
It also names the Internet Archive capture of each address that had one on 2026-11-20.
Every sentence restates a fact in the project's words and copies no wording or table of a source whose license doesn't permit it.
Where two sources disagree, the section names both, and the last sections collect the disagreements and the sources without a copy.
A fact of a source stays a claim about the delivered unit until a device acceptance record supplies the measurement.

## Board

The [saved overview](upstream/knob/README.md) builds the board around an ESP32-P4NRW32X with 32 MB of pseudo-static RAM in its package.
The [documentation overview](https://docs.waveshare.com/ESP32-P4-Knob-Touch-AMOLED-1.75X) adds 32 MB of flash on the board.
The [store page](https://www.waveshare.com/esp32-p4-knob-touch-amoled-1.75.htm) lists a 1.75-inch AMOLED panel of 466 × 466 pixels with a CO5300 display controller and a CST9217 capacitive controller.
The panel uses the Display Serial Interface (DSI) of the Mobile Industry Processor Interface (MIPI) alliance, as the documentation overview states.
The documentation overview names an ESP32-D0WD-V3 with 2 MB of flash as the wireless coprocessor.
It places the AXP2101, the PCF85063, the QMI8658, the ES8389, and the ES7210 on the main board.
It places the vibration motor, the `PWR` and `BOOT` keys, the USB Type-C port, the 3.5 mm jack, and the battery header on an adapter board.
Its four variants `1.75S`, `1.75S-EN`, `1.75B`, and `1.75B-EN` come in a silver case for S and a black case for B.
The variants without EN carry a 3.7 V 800 mAh battery, and every variant holds a 1 GB card in its slot.
The [resource page](https://docs.waveshare.com/ESP32-P4-Knob-Touch-AMOLED-1.75X/Resources-And-Documents) links the data sheets of the ESP32-P4, the ESP32, the CO5300, the ES8389, and the ES7210.
It also links the data sheets of the AXP2101, the PCF85063A, and the QMI8658C, and the reference manual of the ESP32-P4.
It links no schematic.
The [saved board notes](upstream/boards/docs/BOARDS.md) say that the publisher compared the pins with a schematic that it doesn't publish.
The documentation overview takes its connection tables from the board definition of the examples.
Its tables repeat the [saved peripheral definition](upstream/boards/boards/esp32_p4_knob_touch_amoled_1_75/board_peripherals.yaml) and add no second witness for a pin.

The [saved pin configuration](upstream/knob/examples/arduino/libraries/board_config/pin_config.h) names the General Purpose Input Output (GPIO) pins of the ESP32-P4 that the board wires.
It and the saved peripheral definition put the shared bus on GPIO7 for `SDA` and GPIO8 for `SCL`.
Both put the audio stream on GPIO13 for `MCLK`, GPIO12 for `BCLK`, and GPIO10 for `WS`.
Both send data to the ES8389 on GPIO9 and take data from the ES7210 on GPIO11.
The documentation overview enables the NS4150B amplifier of the adapter board through GPIO53 at a high level.
The [saved device definition](upstream/boards/boards/esp32_p4_knob_touch_amoled_1_75/board_devices.yaml) switches that amplifier at level 1, and the saved pin configuration names GPIO53 as its pin.
In the saved peripheral definition, turning the knob clockwise pulls GPIO20 low and turning it counterclockwise pulls GPIO21 low.
The saved pin configuration and the documentation overview drive `IN1` and `IN2` of the DRV8837 from GPIO22 and GPIO23.
The saved peripheral definition reads the `BOOT` key on GPIO35 and the `PWR` key on GPIO2, both as active-low inputs with pull-ups.
The saved pin configuration puts the clock interrupt on GPIO3 and the two motion sensor interrupts on GPIO4 and GPIO5.
The saved device definition resets the panel through GPIO29 at a low level.
It resets the capacitive controller through GPIO27 at a low level and reads the interrupt of that controller on GPIO26 at a low level.
The saved pin configuration gives the card slot GPIO43 for `CLK`, GPIO44 for `CMD`, and GPIO39 through GPIO42 for the four data lines.
The [saved transport configuration](upstream/knob/examples/esp-idf/common/knob_wireless/sdkconfig.defaults.wireless) gives the coprocessor link GPIO18 for `CLK`, GPIO19 for `CMD`, and GPIO14 through GPIO17 for data.
It gives the coprocessor GPIO54 for its enable line at a high level and GPIO6 for its boot strap.

The documentation overview connects one plug orientation of the USB Type-C port to a CH343P bridge on UART0 of the chip.
The chip sends on GPIO37 and receives on GPIO38 there.
The other orientation connects the high-speed USB 2.0 port of the chip.
The [instructions for use](https://docs.waveshare.com/ESP32-P4-Knob-Touch-AMOLED-1.75X/Instructions-For-Use) and the [documentation answers](https://docs.waveshare.com/ESP32-P4-Knob-Touch-AMOLED-1.75X/FAQ) add that flipping the plug powers the board up again.
The [ESP32-P4 data sheet](https://documentation.espressif.com/esp32-p4_datasheet_en.pdf) fixes both signals of UART0 on GPIO37 and GPIO38 through the pin multiplexer.
That data sheet gives the console pins a second witness.
The documentation answers give 115200 baud for the basic examples of both frameworks and 2,000,000 baud for the factory app.
The [saved flashing instructions](upstream/knob/firmware/README.md) write the factory image at address `0x0` in `DIO` mode at 80 MHz for 32 MB of flash.
They use a link of 921600 baud.
The [saved board defaults](upstream/boards/boards/esp32_p4_knob_touch_amoled_1_75/sdkconfig.defaults.board) select `QIO` flash of 32 MB and the `HEX` mode of the memory at 200 MHz.
They lower the log level of the bootloader so that the bootloader fits below the partition table at `0x8000`.

The saved pin configuration counts level 1 as a press of the `PWR` key and notes that the key reaches `SYS_OUT` through a BSS138 inverter.
The documentation overview and the documentation answers put that inverter between the key and GPIO2.
They state that GPIO2 reads high while a finger holds the key and low after release.
They also connect the key to the `PWRON` input of the AXP2101.
The saved peripheral definition and the [saved side key example](upstream/knob/examples/esp-idf/02_buttons/main/main.c) count a press at the low level instead.
The saved side key example samples both keys every 10 ms and accepts a level after it holds for 30 ms.

The documentation answers describe the knob as two independent direction switches with one pulse per detent instead of a quadrature encoder.
The instructions for use say that the knob detects rotation alone.
The [saved knob service](upstream/knob/examples/factory/components/app_services/knob_service.c) records a closure of at least 5 ms per detent and at least 12 ms between detents.
It records contact bounce well under 1 ms, accepts a level after 2 ms, and counts a detent once, when its switch first holds low.
No source states the number of detents per revolution.

## ESP32-P4

The ESP32-P4 data sheet gives the ESP32-P4NRW32X 32 MB of memory in the package on a 16-line interface at 1.8 V.
It lists chip revision v3.x for that part.
It requires flash outside the package for the app, which the board supplies.
GPIO35, GPIO36, GPIO37, and GPIO38 choose the boot mode at reset.
GPIO34 selects the source of the debug signals during early boot.
GPIO35 has a weak pull-up that selects the boot from flash, and GPIO36, GPIO37, and GPIO38 float without an outside resistor.
Download boot needs GPIO35 low together with GPIO36 high.
It accepts the serial port, both USB paths, and the device path of the Serial Peripheral Interface (SPI).
The [saved boot mode page](upstream/esptool/docs/en/advanced-topics/boot-mode-selection.rst) of the flashing tool enters the serial bootloader when GPIO35 is low at reset.
That page asks for GPIO36 high and calls both pins low an invalid combination.
No publisher source of the board states the level of GPIO36 at reset.
The data sheet describes the VO3 and VO4 output regulators, which supply 0.5 V to 2.7 V or 3.3 V to outside parts.
The documentation overview feeds `VDD_MIPI_DPHY` from `LDO_VO3` at 2.5 V.
The [saved device definition](upstream/boards/boards/esp32_p4_knob_touch_amoled_1_75/board_devices.yaml) sets regulator channel 3 to 2500 mV for the display link.
The data sheet gives slot 0 of the card host the pins GPIO39 to GPIO48 through the pin multiplexer.
It lets slot 1 take any pins through the GPIO matrix.
It places GPIO39 through GPIO44 in the `VDD_IO_5` supply domain.
The [ESP32-P4 reference manual](https://documentation.espressif.com/esp32-p4_technical_reference_manual_en.pdf) gives the system timer two 52-bit counters, `UNIT0` and `UNIT1`.
Both count a 16 MHz clock derived from the 40 MHz crystal.
The [saved vibration service](upstream/knob/examples/factory/components/app_services/haptic_service.c) reports that a spinning motor makes both counters jump back by seconds.

The [saved marking record](upstream/esp-chip-errata/docs/en/01-chip-identification/esp32p4/chip-marking-identification.rst) reads the revision from one letter of the manufacturing code.
That letter is F for v3.0, G for v3.1, and H or J for v3.2.
The [saved fuse record](upstream/esp-chip-errata/docs/en/01-chip-identification/esp32p4/efuse-field-identification.rst) reads the revision from `EFUSE_RD_MAC_SPI_SYS_2_REG`.
Bits 23, 5, and 4 hold the major number, and bits 3 to 0 hold the minor number.
The [saved errata summary](upstream/esp-chip-errata/docs/en/02-errata-summary/esp32p4-errata-summary.rst) limits the bus erratum `I2C-308` to the revisions older than v3.0 and spares the later ones.
Six errata affect v3.0 alone: `Analog-765`, three memory interface errata, a boot code erratum, and a transfer controller erratum.
The summary lists `ROM-770` for v3.1 alone and `ROM-816` for v3.2 alone.
The [saved regulator erratum](upstream/esp-chip-errata/docs/en/03-errata-description/esp32p4/output-regulators-cannot-generate-a-reliable-supply-when-peripheral-power-domain-is-off.rst) concerns revision v3.0.
On that revision, the output regulators lose a reliable supply while the peripheral power domain is off.
Its workaround keeps that domain on in light sleep when a regulator supplies board parts, and revision v3.1 fixes the fault.
The saved overview asks Arduino users for revision 3.00 or newer.
The [saved wireless build record](upstream/knob/examples/arduino/libraries/KnobWireless/NOTICE) builds for revision 3.1 or newer.

## ESP32-D0WD-V3 coprocessor

The [ESP32 data sheet](https://documentation.espressif.com/esp32_datasheet_en.pdf) lists the ESP32-D0WD-V3 as a dual-core chip of revision v3.0 or v3.1.
It carries no flash in its 5 mm package, so the 2 MB of flash that the documentation overview names sits beside it.
Its part name marks Wi-Fi in the b, g, and n modes with dual-mode Bluetooth.
The data sheet states compliance with Bluetooth 4.2 for both Classic Bluetooth and Bluetooth Low Energy (BLE).
The documentation overview runs the coprocessor at 240 MHz.
The documentation answers state that the ESP32-P4 has no radio of its own.
They give the coprocessor 2.4 GHz Wi-Fi in the b, g, and n modes, Classic Bluetooth, and BLE 4.2.
The [saved marking record of the coprocessor](upstream/esp-chip-errata/docs/en/01-chip-identification/esp32/chip-marking-identification.rst) reads revision v3.0 from an E and v3.1 from a G.
Those letters sit in the tracking information of the package marking.
The [saved fuse record of the coprocessor](upstream/esp-chip-errata/docs/en/01-chip-identification/esp32/efuse-field-identification.rst) reads the same revisions from five fuse and register bits.
The saved transport configuration selects the `esp-extconn` component with both radios over slot 1.
That link uses Secure Digital Input Output (SDIO), and the configuration names the controller target `esp32`.
The [saved component readme](upstream/esp-extconn/README.md) of release 0.4.0 names the ESP32-P4 as its host and the ESP8689 as its only target.
The same readme offers Wi-Fi in the b, g, and n modes, Classic Bluetooth, and BLE 4.2, and it carries both radios over SDIO alone.
The [saved boot sequence](upstream/knob/examples/factory/components/esp-extconn/src/ext_boot.c) drives the boot strap low and toggles the enable line in 30 ms steps.
It claims regulator channel 4 for the bus and starts the 4-bit bus at high speed.
It writes the radio firmware into the coprocessor at each boot.
The saved device definition labels the coprocessor an ESP32-C6, which contradicts the transport configuration and both product pages.

## CO5300 panel controller

The [CO5300 specification](https://files.waveshare.com/wiki/common/Co5300_Datasheet.pdf) drives AMOLED panels of up to 480 source columns and 480 lines.
It accepts one or two DSI data lanes, and one lane carries up to 500 Mbit/s.
Its total bit rate reaches 500, 360, or 320 Mbit/s for 24-, 18-, or 16-bit pixels.
The saved device definition runs one lane at 480 Mbit/s with RGB565 pixels at a pixel clock of 16 MHz.
That clock carries 256 Mbit/s of pixel data at 16 bits per pixel.
Its horizontal timing has 466 active pixels with a back porch of 32, a pulse of 4, and a front porch of 32.
Its vertical timing has 466 active lines with a back porch of 12, a pulse of 4, and a front porch of 18.
The specification asks for a low pulse of at least 10 µs on the reset line and ignores pulses under 5 µs.
It needs 5 ms after release before a command, and it refuses a sleep out command for 120 ms after a reset.
The [saved panel driver](upstream/esp_lcd_co5300/esp_lcd_co5300_mipi.c) holds the reset line high for 5 ms, low for 10 ms, and high for 120 ms.
The specification needs 5 ms after sleep out `0x11` before the next command and 120 ms before the booster runs.
The driver waits 400 ms before display on `0x29`.
The specification gives command `0x51` one brightness byte from `0x00` for the lowest level to `0xFF` for the highest.
It resets that byte to `0x00`.
The driver's table writes `0xFF` there.
Its brightness call writes the percentage times 255 divided by 100, rounded down.
The specification gives command `0x3A` the value `0x55` for 16 bits per pixel in both of its format fields, and its reset value `0x77` selects 24 bits.
The driver writes `0x00` to the address mode `0x36` and `0x55` to the pixel format `0x3A`.
It writes the column range `0x2A` from 6 through 471 and the row range `0x2B` from 0 through 465.
Its start reads three identity bytes with command `0x04` and writes them to its log alone.
The driver sends display on `0x29` and display off `0x28` on its [serial transport](upstream/esp_lcd_co5300/esp_lcd_co5300_spi.c) alone.
Whether the panel takes them over the display link stays open.

## CST9217 capacitive controller

The resource page links no data sheet of the CST9217, so the facts of this controller come from publisher code alone.
The documentation overview and the [saved controller header](upstream/esp_lcd_touch_cst9217/include/esp_lcd_touch_cst9217.h) give it the 7-bit address `0x5A`.
The [saved display bring-up](upstream/knob/examples/arduino/libraries/board_display/src/board_display.cpp) holds the reset line low for 10 ms and high for 50 ms.
It writes `D1 01 D1 01` to enter command mode.
Each of its reads writes `D0 00` and then reads 10 bytes.
A report carries a contact when byte 6 equals `0xAB`, the low seven bits of byte 5 aren't zero, and the low four bits of byte 0 equal `0x06`.
The horizontal position joins byte 1 with the high four bits of byte 3.
The vertical position joins byte 2 with the low four bits of byte 3.
The [saved controller driver](upstream/esp_lcd_touch_cst9217/esp_lcd_touch_cst9217.c) selects a register with two bytes, waits 2 ms, and reads the content in a second transfer.
At its start, it reads four bytes each from `D1 FC`, `D1 F8`, and `D2 04`.
It tries an exchange five times with 3 ms after each failure before it resets the controller.
The bring-up mirrors a position by subtracting it from 465.
The [saved generic layer](upstream/esp_lcd_touch/esp_lcd_touch.c) subtracts it from 466.

## AXP2101 power manager

The [AXP2101 data sheet](https://files.waveshare.com/wiki/common/X-power-AXP2101_SWcharge_V1.0.pdf) gives the two-wire interface the default address `0x68` for writes and `0x69` for reads.
That address is `0x34` in 7-bit form, as the documentation overview states.
The data sheet reports a good supply on the bus input in bit 5 of status 1 at `00h` and a connected battery in bit 3.
Bits 6 and 5 of status 2 at `01h` report the direction of the battery current: 0 for standby, 1 for charge, and 2 for discharge.
The data sheet describes no function of bit 7 of status 2.
Bits 2 to 0 of status 2 report the charger state, in which 4 names a finished charge and 5 names no charge.
Register `A4h` holds the battery percentage for reading alone.
The [saved power example](upstream/knob/examples/esp-idf/05_axp2101/main/main.c) reads the charge mode from bits 7 to 5.
That reading gives the same numbers while bit 7 reads 0.
The example takes `03h` as the chip identity and accepts `47h` and `4Ah`.
The register list of the data sheet names no register at `03h`.
The example runs the bus at 400 kHz, reads each register with a repeated start, and writes no register.

## PCF85063 real-time clock

The documentation overview names the clock a PCF85063 without a suffix.
The resource page links the [hosted PCF85063A data sheet](https://files.waveshare.com/wiki/common/PCF85063A.pdf), a revision of 2018.
The [PCF85063A data sheet](https://www.nxp.com/docs/en/data-sheet/PCF85063A.pdf) and the [PCF85063TP data sheet](https://www.nxp.com/docs/en/data-sheet/PCF85063TP.pdf) address the chip with `A2h` for writes and `A3h` for reads.
That address is `0x51` in 7-bit form.
Both data sheets place a free RAM byte at `03h`.
Both place the seconds, minutes, hours, days, weekdays, months, and years at `04h` through `0Ah` in binary-coded decimal.
Bit 7 of the seconds register flags a stopped oscillator.
In `Control_1` at `00h`, bit 5 stops the clock, bit 1 selects the 12-hour mode, and bit 0 selects the load capacitance of the oscillator.
The time circuits advance for the first time between 0.507813 s and 0.507935 s after a write clears the stop bit.
Both data sheets block the time registers during an access and keep one pending increment, so each access has to end within one second.
The PCF85063A data sheet counts February 29 in every year whose counter is divisible by four, including year 00.
Its weekday 0 is Sunday, and its reset sets 00:00:00 on January 1, 2000, a Saturday.
Both data sheets run the bus at 400 kHz from 1.8 V to 5.5 V.
The [saved clock example](upstream/knob/examples/esp-idf/09_rtc/main/main.c) runs the bus at 100 kHz, reads seven registers from `04h`, and writes none.

## QMI8658 motion sensor

The documentation overview names a QMI8658 at `0x6B`, whose examples also probe `0x6A`.
The resource page links the [QMI8658C data sheet](https://files.waveshare.com/wiki/common/QMI8658C.pdf).
The data sheet places the chip at `0x6A` when its `SA0` pin stays unconnected and at `0x6B` when an outside resistor pulls the pin up.
Its identity register at `00h` reads `05h`.
In Control 1 at `02h`, bit 6 advances the register address on each byte of a transfer on either bus.
Bit 5 of Control 1 selects big-endian read data on the serial peripheral bus, and it resets to 1.
In Control 2 at `03h`, bits 6 to 4 choose the full scale, where `010` selects ±8 g.
Bits 3 to 0 of Control 2 choose the output rate, where `0011` selects 1000 Hz and `0101` selects 250 Hz in the normal mode.
Bit 0 of Control 7 at `08h` turns the accelerometer on.
The acceleration of the X, Y, and Z axes fills `35h` through `3Ah` in two's complement, each axis low byte first.
The data sheet gives 4,096 counts for one standard gravity in the ±8 g range.
The [saved motion sensor example](upstream/knob/examples/esp-idf/10_qmi8658/main/main.c) writes `40h` to Control 1, `23h` to Control 2, and `01h` to Control 7.
It names `23h` as ±8 g at 250 Hz, while the data sheet maps `23h` to ±8 g at 1000 Hz.
The example reads six bytes from `35h` every 25 ms and takes 4,096 counts as one standard gravity.

## ES8389 playback codec

The [ES8389 data sheet](https://files.waveshare.com/wiki/common/ES8389_DS.pdf) forms the 7-bit address from `00100` and the levels of its `AD1` and `AD0` pins.
With both pins low, that address is `0x10`.
The saved device definition states the address as `0x20`.
The [codec bus control](https://raw.githubusercontent.com/espressif/esp-audio-dev/4462f991e28c0ed41db0dda735e1291db4252ff5/esp_codec_dev/platform/audio_codec_ctrl_i2c.c) shifts that value right by one bit to `0x10`.
The data sheet runs the serial port as leader or follower with a master clock of 256 or 384 times the sample rate.
It samples from 8 kHz to 192 kHz and runs from 1.8 V to 3.3 V.
Bits 3 to 0 of `0x0C` hold bits 11 to 8 of the frame clock divider of the leader, and `0x0D` holds bits 7 to 0.
The [playback codec driver](https://raw.githubusercontent.com/espressif/esp-audio-dev/4462f991e28c0ed41db0dda735e1291db4252ff5/esp_codec_dev/device/es8389/es8389.c) writes 256 across those two registers in its open sequence.
The data sheet gives registers `0x46` and `0x47` the levels of the two converters in steps of 0.5 dB.
They run from 95.5 dB of attenuation at `0x00` to 32 dB of gain at `0xFF`, and both reset to `0xBF`, which is 0 dB.
The driver writes 191, which is `0xBF`, to both registers, and it reads no identity.
The saved device definition runs the codec as a follower of the stream clocks with the master clock of the chip.
The saved peripheral definition runs the stream at 16 kHz with 16-bit stereo samples.
Its master clock runs at 256 times the sample rate.
No publisher source of the board links a data sheet of the NS4150B amplifier after the codec.

## ES7210 input codec

The [ES7210 data sheet](https://files.waveshare.com/wiki/common/ES7210-datasheet.pdf) describes four input channels with time division output.
It runs the serial port as leader or follower with master clocks of 256 or 384 times the sample rate.
It forms the 7-bit address from `10000` and the levels of its `AD1` and `AD0` pins, so `0x40` means both pins low.
The saved device definition states the address as `0x80`, which the codec bus control shifts to `0x40`.
It runs that bus at 400 kHz.
The data sheet leaves its register map to a user guide that no publisher source links, so the register facts come from the driver.
The [input codec driver](https://raw.githubusercontent.com/espressif/esp-audio-dev/4462f991e28c0ed41db0dda735e1291db4252ff5/esp_codec_dev/device/es7210/es7210.c) gives each input 30 dB at register value 10.
It turns the time division frame on with register `0x12`.
It ends its open sequence with a read of the clock gate register `0x01`, which its start sequence writes back first.
The saved device definition wires the two microphones to the first two inputs and lets only the first data output reach the chip.

## DRV8837 motor driver

The [DRV8837 data sheet](https://www.ti.com/lit/ds/symlink/drv8837.pdf) drives the motor forward while its sleep input is high, `IN1` is high, and `IN2` is low.
It drives the motor backward with the two inputs swapped.
Both inputs low let the motor coast with both outputs at high impedance.
Both inputs high brake the motor with both outputs low.
A low sleep input lets the motor coast whatever the other inputs hold.
The documentation overview runs the motor with `IN1` high and `IN2` low and stops it with both low.
No publisher source of the board states the level of the sleep input.
The saved vibration service spins the motor for 22, 35, or 50 ms per detent and then brakes it for 12, 15, or 18 ms.
It reports about 30 ms of spin-up.
The [saved vibration limits](upstream/knob/examples/factory/components/app_services/include/haptic_service.h) cap one pulse at 500 ms.
The saved vibration service runs a 500 µs timer while the motor spins and for 200 ms afterward.
That timer restores a system timer counter that moved backward.

## Card slot

The documentation overview puts the card slot on host slot 0.
It gives the slot GPIO43 for `CLK`, GPIO44 for `CMD`, and GPIO39 through GPIO42 for the data lines.
The ESP32-P4 data sheet gives its card host two cards with SD 3.0 and 3.01, SDIO 3.0, and 1-, 4-, and 8-bit modes.
It ties slot 0 to the multiplexed pins from GPIO39.
The [saved card host page](upstream/esp-idf/docs/en/api-reference/peripherals/sdmmc_host.rst) of framework release `v5.5.6` routes slot 1 through the GPIO matrix.
It runs slot 1 in the modes other than the Ultra High Speed (UHS) mode UHS-I.
It reserves slot 0 of this chip for UHS-I, which the driver of that release lacks.
It runs SD cards on one or four lines at 20 MHz by default or 40 MHz at high speed.
It takes the signal voltage of the card from outside through `VDDPST_5`, which an on-chip regulator channel can supply.
The saved device definition and the [saved board helper](upstream/knob/examples/esp-idf/common/knob_board/knob_board.c) run the card on slot 0 with four lines at high speed.
Regulator channel 4 supplies the card signals and the coprocessor link together.
The saved device definition leaves that channel to the app.
The saved board helper claims the channel when the card runs without the radio.
The [saved regulator page](upstream/esp-idf/docs/en/api-reference/peripherals/ldo_regulator.rst) shares a fixed channel among users with a count.
It gives an adjustable channel to one user, and it warns of a deviation of 50 mV to 100 mV.
The [saved file system page](upstream/esp-idf/docs/en/api-reference/storage/fatfs.rst) mounts a card with a File Allocation Table (FAT) volume.
Its call `esp_vfs_fat_sdmmc_mount` starts the card and mounts the volume in one step.

## Framework

The [saved scheduler settings](upstream/esp-idf/components/freertos/Kconfig) of release `v5.5.6` default the tick rate to 100 Hz within a range from 1 Hz to 1000 Hz.
The [saved tick conversion](upstream/esp-idf/components/freertos/FreeRTOS-Kernel/include/freertos/projdefs.h) multiplies milliseconds by the tick rate and divides by 1000 in whole numbers.
That conversion rounds down, so a wait of 2 ms, 3 ms, or 5 ms takes zero ticks at the default rate.
The [saved bus page](upstream/esp-idf/docs/en/api-reference/peripherals/i2c.rst) supports the standard mode up to 100 kHz and the fast mode up to 400 kHz.
It keeps the clock of a leader at 400 kHz or below.
It calls the internal pull-ups too weak for high speeds, and it takes the 7-bit form of a device address.
The [saved stream page](upstream/esp-idf/docs/en/api-reference/peripherals/i2s.rst) gives this chip three stream ports and the standard mode two slots in each frame.
In its Philips format, the data trails the word select signal by one bit.
That signal holds each level for half a frame.
An output and an input channel of one port share the bit and word clocks, and one of them leads.
A second channel configured to lead becomes a follower.
The page calls a master clock of 256 times the sample rate enough for most sample widths.
The [saved display link page](upstream/esp-idf/docs/en/api-reference/peripherals/lcd/dsi_lcd.rst) starts the physical layer of the link when it creates the bus.
The saved regulator page gives this chip four regulator channels.
It takes the channel number from the label, so `LDO_VO3` is channel 3.
The [saved timer page](upstream/esp-idf/docs/en/api-reference/system/esp_timer.rst) gives the high resolution timer of this chip 52 bits and one microsecond of resolution.
The [saved general timer page](upstream/esp-idf/docs/en/api-reference/peripherals/gptimer.rst) covers the hardware timers that the motor guard uses.
The [saved storage page](upstream/esp-idf/docs/en/api-reference/storage/nvs_flash.rst) limits a key and a namespace name to 15 characters.
It limits a partition to 254 namespaces.
The [saved USB page](upstream/esp-idf/docs/en/api-reference/peripherals/usb_device.rst) gives the device stack of this chip up to 15 endpoints on dedicated pins.
Eight of them work in both directions and seven work for input alone.
The page asks a high-speed device for a configuration descriptor at each speed.
The [saved access profile page](upstream/esp-idf/docs/en/api-reference/bluetooth/esp_gap_bt.rst) covers discovery, pairing, and security of Classic Bluetooth links.
The [saved input device page](upstream/esp-idf/docs/en/api-reference/bluetooth/esp_hidd.rst) covers the Classic Bluetooth interface for keyboards, mice, and other input devices.
Its second example creates a Classic Bluetooth or BLE input device.
The firmware calls the input device component of the framework instead, whose [saved input device header](upstream/esp-idf/components/esp_hid/include/esp_hidd.h) declares `esp_hidd_dev_init` and `esp_hidd_dev_input_set`.
The [saved attribute server page](upstream/esp-idf/docs/en/api-reference/bluetooth/esp_gatts.rst) covers attribute services.
The three Bluetooth pages list their functions through generated files that the catalog doesn't save.

## Disagreements between sources

The store page names an ES8311 codec and Bluetooth 5 in its list of board parts.
Its own feature list names BLE 4.2, the saved overview names the ES8389, and the documentation overview names both.
The ESP32 data sheet supports the statement of Bluetooth 4.2.
The saved device definition labels the coprocessor an ESP32-C6, while the documentation overview and the store page name an ESP32-D0WD-V3.
The saved component readme names the ESP8689 as the only target of `esp-extconn`, while the saved transport configuration names `esp32`.
The saved pin configuration and the documentation pages read a press of the `PWR` key as high.
The saved peripheral definition and the saved side key example read it as low.
The saved motion sensor example names `23h` in Control 2 as 250 Hz, while the QMI8658C data sheet maps that value to 1000 Hz.
The saved power example reads bits 7 to 5 of status 2 and an identity at `03h`.
The AXP2101 data sheet describes bits 6 and 5 and lists no register at `03h`.
The saved display bring-up mirrors a position from 465, while the saved generic layer mirrors it from 466.
The saved card host page reserves slot 0 for UHS-I, while the publisher's code runs the card on slot 0 at high speed.
The flashing tool page asks for GPIO36 high in download mode, while no publisher source of the board states that level.

## Sources without a copy

No publisher of the board or of the chip offers a data sheet of the CST9217.
The site of the chip publisher served an expired certificate on 2026-11-20.
The board publisher doesn't publish the schematic of the board.
The board publisher's pages link no data sheet of the NS4150B amplifier, the CH343P bridge, or the BSS138 inverter.
