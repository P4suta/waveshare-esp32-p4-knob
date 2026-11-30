# Interaction rules

The rules below bind the input code in `crates/device-core`.
The Web Content Accessibility Guidelines address web content, and the project adopts the cited criteria for the device as its own policy.

## Knob

The knob decoder emits one step per detent, as the [knob decision record](../../../../docs/adr/decode-knob-steps-from-timestamped-switch-samples.md) describes.
The knob has no push switch, so a tap on the panel takes the role that a push has on other knobs.

## Contact gestures

The gesture recognizer classifies the contacts of one finger on the round panel.
A contact that begins outside the round panel completes nothing.
The board crate turns each position of the capacitive controller into a panel point and yields none for a position past the panel.
A report that the controller codec can't read states neither a contact nor a release, so a fault never lifts a finger.
The runtime reads the controller every 10 ms, and the period is a project judgment.
Five unreadable reports in a row cancel the contact, and the number is the publisher's count of attempts.
A cancelled contact completes no gesture, and the knob then runs its plain bindings.
A tap that already waits for a second tap still completes, because its finger lifted before the loss.
`Tap` completes when the finger lifts, and a contact that moves away first completes nothing.
That rule follows the up-event option of [Pointer Cancellation](https://www.w3.org/TR/WCAG22/#pointer-cancellation).
A resting contact becomes `LongPress` after 500 ms on a screen that expects one.
A rest on any other screen completes a tap when the finger lifts.
Apple's [`minimumPressDuration`](https://developer.apple.com/documentation/uikit/uilongpressgesturerecognizer/minimumpressduration) defaults to 0.5 seconds.
The Android [`ViewConfiguration`](https://github.com/aosp-mirror/platform_frameworks_base/blob/8b948e548b782592ae280a3cd9a91798afe6df9d/core/java/android/view/ViewConfiguration.java) source defaults to 400 ms.
`LongPress` completes while the finger still rests and opens the ring menu, which the next input can dismiss.
A contact rests while it stays within 16 pixels of its first point, which is about 1.5 mm on the panel's 266 pixels per inch.
Apple's [`allowableMovement`](https://developer.apple.com/documentation/uikit/uilongpressgesturerecognizer/allowablemovement) defaults to 10 points, and the Android source uses 8 density-independent pixels.
`DoubleTap` needs its second contact between 40 ms and 300 ms after the first tap and within 166 pixels of it.
The Android source uses 40 ms, 300 ms, and 100 density-independent pixels for those three limits.
A tap waits for that window when the active layer binds `DoubleTap`, and it completes at once otherwise.
`Swipe` needs 80 pixels of travel along one axis.
No primary source gives that distance, so it stays a project judgment until a device session tunes it.
[Pointer Gestures](https://www.w3.org/TR/WCAG22/#pointer-gestures) asks for an alternative to every path gesture, so each `Swipe` binding needs a second route through a tap, a side key, or the menu.

## Modifier contact

A contact that rests while the knob turns selects the held knob bindings of the layer.
A layer without a held binding for the direction runs its plain binding.
A contact that a knob step has used as a modifier keeps that role until it ends, also when it moves afterward.
A contact that moves before any step selects no held binding.
A hold binding keeps its modifiers down at the host while its contact holds the knob.
The first step of a hold strokes its opening key, and each further step strokes its moving key.
A step in the other direction moves in the same hold when its binding names the same modifiers.
The hold ends when the contact lifts or leaves the sight of the controller.
It also ends when the screen or the layer changes and when the link goes down.
A stroke of another binding ends the hold first, so a layer with a hold in one direction sends its plain stroke after the release.
A step whose opening stroke finds no room in the pump opens again, so no moving key leaves before its opening key.
A step under the same finger opens again after a link has come back.
The hold sets no time limit, because [Timing Adjustable](https://www.w3.org/TR/WCAG22/#timing-adjustable) covers each time limit and the project adds none here.
A contact that never ends keeps the modifiers down, which the project accepts as the cost of that choice.
A contact that rests longer than the `LongPress` time before its first step opens the ring menu and begins no hold.
A keyboard firmware [macro page](https://github.com/qmk/qmk_firmware/blob/6facb7a079740f975c41c9ae8d95f0735097933e/docs/feature_macros.md) releases its modifier 1000 ms after the last tap instead.
The hold needs a finger and the knob at once, so the knob with both keys alone runs no hold.
The recognizer then treats the contact as consumed, and it completes no gesture when the finger lifts.

## Side keys

The key decoder applies the hold rule of the knob decoder to the `BOOT` key and the `PWR` key.
A press completes when the closed level has held, so a held key counts as one press and a bounce counts as none.
The device accepts a key level after 30 ms and samples the keys every 10 ms while a level settles.
Both durations come from the side key example that the [hardware reference](hardware.md) cites.
Samples at edges alone never complete a hold, so the adapter keeps that period until the level counts.
One pair of samples adds at most 20 ms to a hold, which is a project judgment of two sampling periods.
When both keys complete in one sample, the `BOOT` press counts first and the `PWR` press counts on the screen that results.
Both keys belong to navigation, so no profile binds them.

## Layers

A profile holds up to eight layers, eight macros, and four pages of soft keys, and one layer is active.
A page holds a name and one to five soft keys, and a soft key holds a name, an icon, and one action.
A layer binds each trigger to one action and sets how many strokes a step sends, the turning direction, and the haptic tick.
The triggers are the knob steps with and without a resting finger, `Tap`, `DoubleTap`, and the four directions of `Swipe`.
A layer holds the icon of its view, and a stored profile keeps that icon as a code that no new icon changes.
A layer can ask for acceleration.
A step within 80 ms of a step in the same direction then sends twice the strokes, and a step within 40 ms sends four times the strokes.
One step never sends more strokes than one run of the report pump holds, so a step that meets an idle pump loses none.
A host that takes reports slower than the knob turns fills that run, and the pump drops and counts the further strokes.
Acceleration multiplies a binding of one report, and a macro keeps the strokes of its layer.
A step after a turn back sends the plain strokes of its layer.
A backward timestamp between two steps hides their spacing, so the later step counts as slow.
The timestamp of any event counts there, so a clock fault turns acceleration off for one step and never on.
Both spacings are project judgments until a device session tunes them.
A binding that sends a report has to press a key, a modifier, a control, or a button, or it has to move the pointer.
A layer change wraps at both ends of the profile.
A temporary layer gives way to the home layer after a quiet period without input.
A finger on the panel and a tap that waits for a second tap count as input, so the period starts after both.
A contact off the panel counts as none.
The board crate sets that period to five seconds, which is a project judgment until a device session tunes it.
A layer that the profile lacks gives way to the home layer at the next event.
A binding can ask the host to run a command by a number, and the host maps that number to its own command, so the binding sends no report.
A host can select one of the four stored profiles, and the selection takes the home layer of that profile on the layer view.
A selection lets go of every key, modifier, control, and button, and it drops a tap that waits for a second tap.
A binding can select the next filled slot, the previous filled slot, or one slot from 0 to 3 in the same way.
The knob then reaches a second profile without a host.
The next and the previous change skip empty slots and wrap, and a change to an empty slot or to the active slot selects nothing.
A layer whose knob step turns the volume shows the output volume that the host reports, and a silenced output shows as zero.
Another layer shows no level, and the view shows none before the host reports a volume.
The core names the view of the panel, which is the view of the active layer or the ring menu.
A transition names the view where it ends once, and it names none when it ends where it began.

## Built-in profile

The device runs the `Desk` profile until a host or a card supplies another one.
The profile holds the layers `Volume`, `Scroll`, `Media`, `Zoom`, `History`, `Brightness`, `Jog`, and `Switch`.
Each usage comes from version 1.5 of the [USB usage tables for human interface devices](https://usb.org/sites/default/files/hut1_5.pdf).
Section 10 of that document holds the keyboard page, and section 15 holds the consumer page.
Its `Volume` layer turns the volume, mutes on a tap, and plays or pauses on `DoubleTap`.
A held contact turns that layer to the next or the previous track.
The layer sends the usages `Volume Increment` at `0xE9`, `Volume Decrement` at `0xEA`, `Mute` at `0xE2`, and `Play/Pause` at `0xCD`.
Its `Scroll` layer scrolls down on a clockwise step, and a held contact pans right on a clockwise step.
The `Scroll` layer alone accelerates.
Its `Media` layer turns to the next or the previous track and plays or pauses on a tap.
A held contact turns that layer to the volume.
The layer sends the usages `Scan Next Track` at `0xB5` and `Scan Previous Track` at `0xB6`.
Its `Zoom` layer sends Command with the key `= and +` clockwise and with the key `- and (underscore)` counterclockwise.
Apple's [Safari shortcuts](https://support.apple.com/guide/safari/keyboard-shortcuts-and-gestures-cpsh003/mac) give Command-Plus Sign and Command-Minus Sign for the zoom of a page.
The layer sends the plus key without Shift, which is a project judgment until a device session tries it.
Its `History` layer sends Shift-Command-Z clockwise and Command-Z counterclockwise.
Apple's [Mac keyboard shortcuts](https://support.apple.com/en-us/102650) give those chords for redo and undo.
Its `Brightness` layer sends the usages `Display Brightness Increment` at `0x6F` and `Display Brightness Decrement` at `0x70`.
A held contact turns that layer to the keys F15 and F14 as a second encoding of the same request.
No Apple page that the project read states those two keys, so the pair stays a guess.
A device session has to choose between both encodings.
Its `Jog` layer sends the right and the left arrow key, and a held contact turns it to the down and the up arrow key.
Its `Switch` layer sends Control-Tab and Control-Shift-Tab, which the Safari page gives for the next and the previous tab.
A held contact holds Command on that layer for the app switcher.
The first step of a hold strokes Tab, a further clockwise step strokes Tab again, and a further counterclockwise step strokes the Left arrow key.
Apple's [shortcut overview](https://support.apple.com/guide/mac-help/keyboard-shortcuts-mchlgtd_kbd01/mac) says to keep holding Command and press Tab to cycle through the open apps.
Apple's [window page](https://support.apple.com/guide/mac-help/work-with-app-windows-mchlp2469/mac) moves with the Left or the Right arrow key and chooses with the release of the Command key.
The first step opens the switcher in either direction, so a first counterclockwise step also highlights the previous app.
One stroke of Command-Tab for each step would alternate between two apps, so the layer holds the modifier.
Command with the Left arrow key reaches the front app when the host shows no switcher, and a device session has to observe that case.
The window page cancels with Escape or the Period key before the release, and the knob binds no cancel.
The profile also holds three pages of soft keys, `Edit`, `Function`, and `Spaces`.
`Edit` holds the keys `Undo`, `Redo`, `Cut`, `Copy`, and `Paste`.
They send Command-Z, Shift-Command-Z, Command-X, Command-C, and Command-V.
The Mac keyboard shortcuts page gives those chords for the five commands.
The keyboard page of the usage tables holds the keys `c` at `0x06`, `v` at `0x19`, `x` at `0x1B`, and `z` at `0x1D`.
`Function` holds the keys F13, F16, F17, F18, and F19, at the usages `0x68` and `0x6B` to `0x6E`.
No layer of the profile sends those five keys, so each one stays free for a shortcut that a person sets on the host.
The page leaves out F14 and F15, which the `Brightness` layer sends.
The keyboard page marks F13, F14, and F15 for a Mac and marks no function key after them.
A device session has to confirm that a Mac takes F16 to F19.
`Spaces` holds the keys `Left`, `Right`, and `Last app`.
`Left` and `Right` send Control with the Left or the Right arrow key.
Apple's [spaces page](https://support.apple.com/guide/mac-help/work-in-multiple-spaces-mh14112/mac) gives those chords for the move between spaces.
Both chords left the knob for those keys, because the `Switch` layer has one pair of steps under a contact.
`Last app` sends one stroke of Command-Tab, which the window page gives for the previous app.
That key reaches the previous app with the knob and both keys, without a finger on the panel.
The two space keys show double arrows, and `Last app` shows the keyboard icon.
A chord names key positions, so its character follows the keyboard layout that the host applies to the device.
`Swipe` to the left selects the next layer, and `Swipe` to the right selects the previous one.
The ring menu reaches every layer without a path and serves as the second route of both.
A test rejects a built-in layer whose `Swipe` binding has neither the menu nor another trigger as its second route.
A device session has to confirm each usage, each chord, and the scroll direction on the host.

## Menu

The `BOOT` key or `LongPress` opens the ring menu on the layer view, with the active layer highlighted.
The ring shows the layers of the profile in their order, clockwise from the top.
A knob step moves the highlight by one entry, wraps at both ends, ticks the motor, and sends no report.
The `BOOT` key or a tap on the middle chooses the highlighted layer, and a tap on a ring entry chooses that entry.
The `PWR` key closes the menu and keeps the layer.
A tap between the entries and a finger path change nothing.
The finger that opened the menu chooses nothing when it lifts, because the recognizer completes one gesture for one contact.
The layer view alone expects `LongPress`, so a finger that rests on an entry of the menu and lifts chooses like a tap.
A change of view closes the gestures of the earlier view.
The rule covers a screen that opens or closes, a highlight that moves, and a layer that a binding or another profile changes.
A tap that waits for a second tap then runs its binding at once on the layer where it began.
The tap runs nothing when the profile no longer holds that layer.
A finger that rests through the change completes no gesture when it lifts, also as the second contact of a double tap.
The finger still rests on the panel, so a knob step on a layer runs the held binding of that layer.
A layer action that keeps the layer changes no view and closes no gesture.
A layer change resolves where it leads after the settle, so it starts from the layer that a settled tap entered.
The menu sets no time limit, so it stays until a person chooses or goes back.
A temporary layer stays while the menu shows, and its quiet period starts again when the menu closes.
A link that drops or comes up changes nothing in the menu.
The `PWR` key opens the system list on the layer view.
The project adopts five criteria of the [Web Content Accessibility Guidelines 2.2](https://www.w3.org/TR/WCAG22/) for those rules.
[Keyboard](https://www.w3.org/TR/WCAG22/#keyboard) asks that a keyboard operates every function, and the knob with both keys stands for the keyboard here.
[No Keyboard Trap](https://www.w3.org/TR/WCAG22/#no-keyboard-trap) asks for a way back with the same means, which the `PWR` key gives.
On every screen outside the layer view, a `Swipe` to the left or to the right leaves the screen as the `PWR` key does, like the back gesture of a phone.
The layer view keeps the bindings of its profile for each `Swipe`, and a vertical `Swipe` changes nothing on the other screens.
A person who used the device asked for the gesture, and the `PWR` key stays its route without a path.
A `Swipe` down that begins in the 70 rows along the top of the panel completes `PullDown`, which opens the system list from the layer view as the `PWR` key does.
The [Wear OS help](https://support.google.com/wearos/answer/6056897) opens its quick settings with the same gesture from the top of the screen.
A `Swipe` down that begins below the band keeps the binding of the profile, and `PullDown` acts as a `Swipe` down on the other screens and under a host dial.
The band of 70 rows is a project judgment until a device session tunes it, and the `PWR` key stays the route without a path.
[Timing Adjustable](https://www.w3.org/TR/WCAG22/#timing-adjustable) covers each time limit, so the menu has none.
[Consistent Navigation](https://www.w3.org/TR/WCAG22/#consistent-navigation) asks for the same relative order each time, so the ring keeps the order of the profile.
[Consistent Identification](https://www.w3.org/TR/WCAG22/#consistent-identification) asks that one function keeps one identity, so each key keeps its role on every screen.
The return of a temporary layer after its quiet period is a time limit too.
The built-in profile holds no temporary layer, so the host link issue has to add the setting that turns that limit off.

## System list

The `PWR` key opens the system list on the layer view, with its first row highlighted.
The list holds the row `Keys` when the profile holds a page of soft keys and a host takes reports, and then the rows `Settings`, `Tools`, and `Device`, which show no value.
A board with either radio part adds the row `Wireless` at the end, so a profile with soft keys fills all five places.
The row `Settings` opens the settings list of `Display`, `Vibration`, and `Sound` with `Display` highlighted.
The chosen row `Vibration` or `Sound` shows its present value.
The row `Display` opens the display list of `Brightness`, `Dim after`, `Screen off`, and `Rotation` with the brightness highlighted.
The row `Device` opens the device list of `Battery`, `Diagnostics`, `Audio`, `Microphones`, and `Program`.
The row `Diagnostics` opens the diagnostics list of the sheets `Bus`, `USB`, `Card`, `Host link`, and `Profiles`.
The rows `Audio`, `Microphones`, and `Program` open their sheets, because the diagnostics list holds five rows already.
The [row decision record](../../../../docs/adr/spend-the-last-device-row-on-the-program-page.md) states where the wireless pages go once the device list is full.
The row `Wireless` opens the wireless list with its first row highlighted.
The list holds the row `Bluetooth` on a board with the Bluetooth part and then the row `Wi-Fi` on a board with the Wi-Fi part while the store keeps credentials.
Before `knobctl wifi` keeps credentials, the page of the row `Wi-Fi` would name no network, so the list leaves the row out.
The row `Bluetooth` opens the Bluetooth list, whose row `Host` shows the radio host that takes the reports of the radio.
Its values list offers `Host 1`, `Host 2`, and `Host 3`, and a moving highlight switches no host before the `BOOT` key keeps one.
A kept host moves the radio after the releases of the host that carries, and the radio counts as lost until the next host comes up.
The row `Pair` asks the radio to forget the bond of the chosen host and to accept a new host in its place, after the same releases, and the list stays.
The row `Wi-Fi` follows `Bluetooth` on a board with both parts and opens the sheet `Wi-Fi`.
The chosen row of each list shows the present value of its setting, and each list moves and takes taps like the system list.
A board with one radio part shows a wireless list of that row alone, where a step or a tap beside the row moves nothing.
The [grouping decision record](../../../../docs/adr/group-the-system-list-into-settings-tools-and-the-device.md) states why the system list holds groups.
A setting stays out of the lists until it has an effect on the device.
A knob step moves the highlight by one row and stops at both ends.
The motor ticks when the highlight moves, so a step at an end ticks nothing.
The `BOOT` key or a tap on the chosen row opens the values of that setting, with the kept value highlighted.
A tap on a row beside the chosen one moves the highlight there, and a tap on an empty row place does nothing.
The brightness offers five values from 20 to 100 percent, and the vibration, the sound, and the rotation offer four values each.
The time to dim offers never, 10, 20, 30, and 45 seconds.
The time to turn off offers never, 1, 2, 5, and 10 minutes, so every pair turns the panel off after it dims.
A kept brightness between two values highlights the nearer one, and the brighter one at an equal distance.
A kept quiet time between two values highlights the nearer one, and the longer one at an equal distance.
The highlight of the values previews a brightness and a strength once it has moved.
A quiet time and a rotation wait for the key, so the screen never turns under the knob.
The `BOOT` key or a tap on the chosen value keeps that value and returns to the list that holds the setting.
The `PWR` key restores the kept value and returns to that list.
The display list returns to the settings list with the row `Display` highlighted.
The settings list and the device list return to the system list with their own row highlighted, and the system list returns to the layer view.
These screens expect neither `LongPress` nor a second tap, so a finger that rests on a row and lifts counts as a tap.
These screens set no time limit, a link change changes nothing on them, and a temporary layer stays under them.
The runtime writes the kept settings when they differ from the record that the store last gave or took.
A store that takes no write leaves the kept value in effect until the restart, and the next keep writes again.
A panel that starts again takes the brightness of that time, and a brightness that the panel refuses starts the panel again.
The project adopts four more criteria of the accessibility guidelines and two W3C patterns for those rules.
[On Focus](https://www.w3.org/TR/WCAG22/#on-focus) asks that focus starts no change of context, so a highlight on the system list changes no setting.
[On Input](https://www.w3.org/TR/WCAG22/#on-input) asks that a changed setting causes no change of context without advice, so a rotation waits for its key.
[Focus Visible](https://www.w3.org/TR/WCAG22/#focus-visible) asks for a visible focus indicator, which the filled row gives.
Success criterion [2.4.11](https://www.w3.org/TR/WCAG22/#focus-not-obscured-minimum) asks that the focused component stays in view, so the chosen row holds the middle place.
The [grid pattern](https://www.w3.org/WAI/ARIA/apg/patterns/grid/) starts an edit on Enter and lets Escape undo it, which the `BOOT` key and the `PWR` key do here.
The [listbox pattern](https://www.w3.org/WAI/ARIA/apg/patterns/listbox/) sets the focus on the selected option, so the values open on the kept one.
The listbox pattern recommends keys for the first and the last option of a list with more than five options.
Each setting offers five values or fewer for that reason, and each list holds five rows or fewer.
A list past five rows has to add a way to both ends.
The [display decision record](../../../../docs/adr/group-the-display-settings-under-one-row-of-the-system-list.md) states why the four display settings share one row.
Three Apple pages on the crown, the settings, and sliders returned a title alone on 2026-11-16, so no Apple source supports these rules.

## Soft keys

A profile with a page of soft keys shows the row `Keys` first on the system list.
The `BOOT` key or a tap on that row opens the first page with its first key highlighted.
The key grid shows the name of the page over its keys, which fill the cells in order from the top left.
A profile with more than one page shows the key `More` in the sixth cell of each page.
A knob step moves the highlight to the next cell that holds a key, stops at both ends of the page, and sends no report.
The `BOOT` key runs the action of the highlighted key.
A tap on a key moves the highlight to that key and runs its action.
The motor ticks once for each press of a key and for each move of the highlight.
With the vibration off, a press of the highlighted key changes nothing on the device, and the host shows its effect.
The key `More` opens the next page at its first key and returns from the last page to the first one.
The `PWR` key returns to the system list with the row `Keys` highlighted.
A key that changes the layer leaves the grid for the view of that layer.
The grid marks no key under a finger, so a contact changes no view before it lifts.
The grid sets no time limit, a link change changes nothing on it, and a temporary layer stays under it.
A grid whose page the profile no longer holds shows the first page, and a grid without a page gives way to the system list.
A system list whose highlighted row the profile no longer holds highlights its first row.
[Pointer Gestures](https://www.w3.org/TR/WCAG22/#pointer-gestures) asks that a single pointer without a path operates each function that a path operates.
The grid changes its page by a key for that reason and uses no finger path.
The grid follows the up-event option of [Pointer Cancellation](https://www.w3.org/TR/WCAG22/#pointer-cancellation), which needs a way to cancel a function before it completes.
A key runs when the finger lifts, and a finger that moves away runs nothing.
That criterion counts a function that emulates a key press as essential, so it would also accept a key that runs at the first contact.
The grid keeps the up-event option, so a soft key acts like every other tap on the device.
[Keyboard](https://www.w3.org/TR/WCAG22/#keyboard) asks that a keyboard operates every function.
The knob with the `BOOT` key reaches every key of every page, so the grid needs no finger.
[Consistent Navigation](https://www.w3.org/TR/WCAG22/#consistent-navigation) asks that a repeated navigation mechanism keeps its relative order.
The key `More` keeps the sixth cell on every page for that reason.

## Diagnostics

The sheet `Bus` shows the answers of the power manager, the motion sensor, and the real-time clock, one line each, and the last sample of the sensor.
A line states `not read` before the first reading, `no answer` for a chip that took no transfer, and `chip` with the identity byte of another chip.
The power manager shows its identity, both status registers, and its percentage register in hexadecimal digits.
The motion sensor shows its identity and whether its setup held, and the line under it shows its last sample in counts.
The clock shows whether its oscillator stopped and its free byte from the reading at the start or after the last written host time.
The bus task passes new answers at most once in each power period, and a frame follows only while the sheet shows.
A knob step, the `BOOT` key, and a tap change nothing on the sheet, and the `PWR` key returns to the diagnostics list.
The [bus sheet decision record](../../../../docs/adr/show-the-answers-of-the-bus-chips-on-a-diagnostics-page.md) states why the sheet shows answers instead of verdicts.
The sheet `USB` follows `Bus` and shows `Host ready` or `No host` over four counters of the USB port.
The counters are the reports that the host took, the reports that failed, the downs of the bus, and the instrument sets that found no host or no room.
Each counter shows up to 99,999 and a plus sign past that.
The core task reads the counters once a second, and a frame follows only while the sheet shows and a counter changed.
The sheet takes the same keys, steps, and taps as the sheet `Bus`.
The sheet `Card` follows `USB`, and opening it by any path checks the card slot once.
It shows `No card`, `No file system`, or `Card ready` with the size and the free space, and `Not checked` before the first check.
A size shows tenths of a gigabyte, whole megabytes, or whole kilobytes in decimal units, and drops the rest, so a line never shows more space than the card holds.
The `BOOT` key on the sheet checks again, a knob step and a tap change nothing, and the `PWR` key returns to the diagnostics list.
No check runs while the sheet stays closed, because a check waits for the card to answer.
The sheet `Host link` follows `Card` and shows three counters of the serial interface since the start, each up to 99,999.
`Frames` counts the frames that arrived whole, `Refused` counts the frames whose check or message failed, and `Departures` counts the times that the program left.
The sheet `Profiles` comes last and states the slot in use on its first line.
Each of its four lines under that one gives the number of a slot with the name of its profile, or `Empty`.
Like `Bus` and `USB`, both sheets take no key, no step, and no tap, and the `PWR` key returns to the diagnostics list.

The sheet `Audio` states the output path of the playback codec on its first line: closed, running, stopped, or failed.
The path shows as closed until a sound first asks for it, and it shows as failed after the codec refused a step.
`Sounds` counts the sounds whose every sample the stream took, and `Refused` counts the sounds that found no running path.
`Dropped` counts the sounds that lost samples to a stream that took none for a second.
Each counter shows up to 99,999 and a plus sign past that, and a sound setting that turns on changes the path and no counter.
The core task reads the path and the counters once a second, and a frame follows only while the sheet shows and one of them changed.
The sheet takes no key, no step, and no tap, and the `PWR` key returns to the device list with the row `Audio` highlighted.

The sheet `Microphones` states the input path of the input codec on its first line: closed, running, stopped, or failed.
The lines `Left` and `Right` give the loudest sample of each microphone in the last second, in whole decibels below full scale.
A line shows dashes for a second without frames and `silent` for a second of silent frames, because the two point at different faults.
The input path runs while the sheet shows on a lit panel, and every other way off the sheet stops it.
A dark panel and an end that shows over the sheet stop it too.
The audio task drains the input channel every 40 ms, and a sound holds the task, so the levels can miss the time of a long signal.
The sheet takes no key, no step, and no tap, and the `PWR` key returns to the device list with the row `Microphones` highlighted.

The sheet `Program` names on its first line each of the USB port, the timer guard, the store, and the stream that failed to start.
It states `All parts started` when none failed and `No part started` when all four failed, because the list of all four outgrows the top line.
The next line gives the reads of the sampler in a second and the samples that found the queue of the core full.
The rate divides the growth of the reads by the time between two readings, so a late tick keeps it, and it shows dashes before two readings.
`Guard repairs` counts the counters of the system timer that the guard put back, and `Panel starts` counts the starts that the display task began.
The last line gives the fewest free bytes of the main stack so far, or dashes where the program can't tell.
Each counter shows up to 99,999 and a plus sign past that.
The core task reads the port once a second, and a frame follows only while the sheet shows and a value changed.
The key levels at the start and the clock waits stay on the console, because the flash already needs the console orientation.
The sheet takes no key, no step, and no tap, and the `PWR` key returns to the device list with the row `Program` highlighted.
The sheet `Wi-Fi` states the link on its first line: `No network`, `Joining`, `Waiting to join`, or `Joined`.
The next line counts the failed joins in a row, and the third line states `Time not synced`, `Time synced`, or `Time sync failed` for the last synchronization of the clock.
A joined link asks for the time at once and asks again an hour after an answer.
A failed ask waits 2 s before the next ask and twice as long after each later failure up to 300 s.
The third line states the answer of the last ask.
The fourth line names the client of the broker for Home Assistant: `No broker`, `Broker waits for Wi-Fi`, `Connecting to broker`, or `Broker connected`.
The core task reads the link and the client once a second, and a frame follows only while the sheet shows and either changed.
A failed synchronization changes the reading but no word of the sheet, so it can repeat the same frame.
The sheet names no byte of the network name, takes no key, no step, and no tap, and the `PWR` key returns to the wireless list with the row `Wi-Fi` highlighted.

The sheet `Gauges` shows up to four gauges that a program on a host gave, each as its label and percentage over a bar filled to that percentage.
It states `No gauges` over `A host sends them` until a host gives gauges, and new gauges take the place of the earlier ones.
A departure of the program keeps the last gauges and states `Host left` over them.
The core task reads the gauges once a second, and a frame follows only while the sheet shows and the gauges changed.
The sheet takes no key, no step, and no tap, and the `PWR` key returns to the tool list with the row `Gauges` highlighted.
[Pause, Stop, Hide](https://www.w3.org/TR/WCAG22/#pause-stop-hide) covers information that updates on its own beside other content, and the sheet shows the gauges alone and leaves with the `PWR` key.

## Battery view

The row `Battery` of the device list shows the percentage that the power manager stated last, or dashes without a reading of a battery.
The `BOOT` key or a tap on the chosen row opens the battery view, and the `PWR` key returns to the device list with the row `Battery` highlighted.
The view names the battery over its percentage, and each digit keeps one cell like the tool views.
Under the percentage it states `Charging`, `Charged`, `On battery`, or `Not charging` from the charge mode and the charger status.
It shows dashes over `No battery` when the power manager states no connected battery, and over `Not read` when the device read no battery.
The rim shows the percentage, and a view without a percentage draws no rim.
A knob step, the `BOOT` key, and a tap change nothing on the view and tick nothing.
The row and the view change when a reading of the power manager differs from the one before, and the bus task takes a reading every two seconds.
[Pause, Stop, Hide](https://www.w3.org/TR/WCAG22/#pause-stop-hide) asks for a way to pause, stop, or hide information that updates on its own beside other content.
The chosen row alone shows the percentage, so a knob step hides it, and the view shows the battery alone and leaves with the `PWR` key.
The [battery decision record](../../../../docs/adr/read-the-battery-between-contact-readings-and-show-it-on-its-own-view.md) states why the battery takes its own view.

## Host dial

A program on a host can show a dial in place of the layer view, with a label, a lowest and a highest bound, and a value between them.
The label follows the rule of a profile name, and the core refuses a dial whose lowest bound reaches the highest one or whose value lies outside the bounds.
The view names the label over the value and states the bounds under it, and the rim shows the share of the range up to the value.
A dial that opens while another screen shows waits under that screen and shows when the layer view returns.
A knob step on the dial moves the value by one, ticks the motor, and sends the host the direction with the value after the step.
A step at a bound keeps the value and ticks nothing, and the host still hears the step.
The `BOOT` key and a tap send the host the value and tick the motor, and no binding of the layer runs while the dial shows.
The dial expects neither `LongPress` nor a second tap, so a long rest counts as a tap, a path does nothing, and a finger that rests through a step taps nothing.
The `PWR` key closes the dial and sends the close to the host, and the next press opens the system list.
A value from the host takes the nearer bound when it lies outside the bounds.
A close or a departure of the program closes the dial without a word back.
A dial that opens or closes on the layer view lets go of a hold and first runs a tap that waited for a second tap on the layer.
A temporary layer stays under the dial and gives way a quiet period after the close.
A dark panel and an end take the first input before the dial, as on every screen.
[No Keyboard Trap](https://www.w3.org/TR/WCAG22/#no-keyboard-trap) asks for a way away from a component with the same means, which the `PWR` key gives on the dial.
The [host dial decision record](../../../../docs/adr/show-a-host-dial-in-place-of-the-layer-view-and-send-its-detents-to-the-host.md) states why the dial takes the place of the layer view and sends its steps to the host.

## Tool screens

The row `Tools` opens the tool list with `Clock` highlighted, and the list holds `Clock`, `Timers`, and `Alarm` in that order, and then `Gauges` once a host gave gauges since the start.
The core task takes the gauges of a host and the kept credentials as one holdings event before the next event, so the core and the panel agree on the rows.
The tool list moves, takes taps, and ticks like the system list, and the `PWR` key returns to the system list with the row `Tools` highlighted.
The row `Timers` opens the timers list of `Timer`, `Stopwatch`, and `Focus` with `Timer` highlighted, and the `PWR` key returns to the tool list with the row `Timers` highlighted.
The row `Gauges` opens the sheet `Gauges`, and the `PWR` key returns to the tool list with the row `Gauges` highlighted.
The [grouping decision record](../../../../docs/adr/group-the-system-list-into-settings-tools-and-the-device.md) states why the three timers share one row.
The `BOOT` key or a tap on the chosen row of a tool opens its view, and the `PWR` key returns to the list of that row with the row highlighted.
Each view other than the clock names the tool over its time and states under the time whether the tool runs, waits at its start, or pauses.
Each digit keeps one cell, so a change of one digit moves no other character.
The rim shows the share of the time that remains on the timer and in a phase, and the second of the minute on the stopwatch.
The views of `Clock` and `Alarm` draw no rim.
The `BOOT` key starts or pauses the timer, the stopwatch, and the focus cycle.
A knob step sets a paused timer by one minute from 1 to 99 minutes, resets a paused stopwatch, and skips a paused phase of the focus cycle.
A step on a running tool, on the clock, or at a limit of the timer changes nothing and ticks nothing.
The clock draws an analog face of the local time that a host gave last or that the real-time clock kept through a restart.
The face holds a mark at each hour near the rim, thicker at 12, 3, 6, and 9, and an hour, a minute, and a second hand from the middle.
The hour hand moves with the minutes, and the face draws the marks and `Not set` without a hand before a host or the real-time clock gives a time.
The stopwatch adds the hours from one hour and holds at 99 hours, 59 minutes, and 59 seconds.
The `BOOT` key gives the start that each phase of the focus cycle waits for.
Four marks under the state count the works of the present round.
The view of `Alarm` shows its set time in hours and minutes over `Off`, `On`, `Clock not set` for an armed tool without a wall time, or `Ringing` while its firing shows.
The `BOOT` key arms and disarms it, and arming, disarming, and leaving the view keep the settings record.
A knob step moves a disarmed set time by 5 minutes, and a step under a resting finger moves it by an hour, past midnight in both directions.
The finger keeps the hour steps until it lifts, even when it wanders.
An armed tool refuses a step and ticks nothing, so a bumped knob leaves the set time alone.
The tools keep running on every other screen.
The end of the timer or of a phase and the firing of `Alarm` take the view on every screen and ask the motor for its signal, whatever the vibration setting.
The speaker plays the three tones of its signal with the pulses of the motor, whatever the sound setting.
The next knob step, key, or tap ends the showing and does nothing else, so an input meant for the end changes no tool and sends no report.
The screen under the end then comes back, and a host selection during the end changes that screen alone.
[Keyboard](https://www.w3.org/TR/WCAG22/#keyboard) asks that a keyboard operates every function, and the knob with both keys reaches every function of every tool.
[No Keyboard Trap](https://www.w3.org/TR/WCAG22/#no-keyboard-trap) asks for a way back with the same means, which the `PWR` key gives on each tool and any input gives on an end.
[Timing Adjustable](https://www.w3.org/TR/WCAG22/#timing-adjustable) covers each time limit that content sets, and the timer and the focus cycle run the times that the user starts.
[Pause, Stop, Hide](https://www.w3.org/TR/WCAG22/#pause-stop-hide) covers information that updates on its own beside other content, and the view of a running tool shows its time alone and leaves with the `PWR` key.
[Interruptions](https://www.w3.org/TR/WCAG22/#interruptions) at the highest conformance level asks that the user can postpone or suppress an interruption.
[Change on Request](https://www.w3.org/TR/WCAG22/#change-on-request) at the same level asks that a change of context starts on request or that a mechanism turns such changes off.
The project adopts neither criterion of that level, and an end meets neither, because it takes the view without a request at that moment.
An end follows a start that the user gave with the `BOOT` key, and a pause before the end suppresses it.
A firing of `Alarm` follows an arming with the same key, and a disarming before the set minute suppresses it.

## Panel light

The core counts the time since the last knob step, key press, contact, motion, or end of a tool.
After the time to dim of the kept settings, the panel shows a quarter of the kept brightness, and at least 1%.
After the time to turn off, the panel turns its pixels off, and a zero time never dims or never turns off.
The defaults dim after 10 seconds and turn off after 1 minute, the shortest choice of each list, as a person who used the device asked.
An input on a dimmed panel lights it fully and acts as usual, because the view stays visible.
The input that wakes a dark panel lights it and does nothing else, so a step sends no report and ticks nothing.
A finger that wakes a dark panel closes every gesture, and its samples reach no gesture until it lifts.
The end of a tool lights the panel, and a host selection, a host time, or a change of the link leaves the light alone.
A motion lights the panel and does nothing else, so it sends no report, ticks nothing, changes no view, and ends no end.
A panel that a motion woke from dark takes the next knob step, key, or contact as its wake, as a dark panel does.
The wake of a motion ends when the panel dims again or when an end lights the panel.
The core counts a motion when a reading of the accelerometer differs from a held reference by more than 0.1 g, summed over the axes.
A difference counts after five still seconds alone, so a device that keeps moving never counts, and a sensor that reads the desk as motion never keeps the panel lit.
The [motion decision record](../../../../docs/adr/wake-the-panel-when-the-device-moves-after-a-still-period.md) states why the rule fails toward a panel that stays dark.
Once a minute of the forward time of the core, the whole frame moves to the next of 25 offsets within 2 px of the middle.
Each step moves each axis by 1 px at most, the path closes on itself, and each start begins at the middle.
A step resets no quiet time, sends no report, ticks nothing, and ends no end, and a dark panel takes nothing for it.
The [Wear OS guide](https://developer.android.com/training/wearables/views/always-on) states that the system shifts the content of a display that needs burn-in protection, and it names no amplitude or period.
The amplitude, the period, and the path are a project judgment, which the [shift decision record](../../../../docs/adr/shift-the-whole-frame-by-up-to-2-px-once-a-minute.md) states.
The same guide asks to avoid solid white areas, and the filled chosen row of a list stays one, so the offset spreads thin strokes alone.

## Rotation

The screens, the layouts, and the hit tests share one upright space.
A kept rotation turns the content clockwise by its quarter turns on the panel.
Under one quarter turn, the content pixel at column 300 and row 100 shows at column 365 and row 300 of the panel.
The core turns each contact into the upright space before the recognizer takes it, so a tap and a finger path follow what the panel shows.
The display turns each frame out of that space while it copies the pixels to the panel.
A contact off the square of the panel keeps its place, so it stays off the panel.
A finger that rests across a kept rotation completes nothing, as with any change of view.
The knob keeps its directions under every rotation.
[Orientation](https://www.w3.org/TR/WCAG22/#orientation) asks that content works in more than one display orientation, so every screen works under each rotation.

## Settings

The settings hold the panel brightness from 1 to 100 percent.
They hold one idle time before the panel dims and one before it turns off.
An idle time of zero means never, any other idle time is five seconds or more, and the panel turns off later than it dims.
The settings also hold the haptic strength, the host's keyboard layout for typed text, and the rotation of the screen content in quarter turns.
The defaults are 60 percent, 10 seconds, 60 seconds, no haptics, the `Us` layout, and no rotation.
No primary source gives those limits and defaults, so they stay project judgments until a device session tunes them.

## Reports

A stroke is one press report that the report pump follows at once with the release of the same identifier, except within a hold.
Equal strokes in a row share one queue slot up to a limit, and the pump drops and counts a stroke without room.
The board crate sets that limit to eight strokes, which is a project judgment until a device session tunes it.
A hold keeps its modifiers down between its strokes, so the report after each press lifts the key alone.
The first stroke of a hold sends the modifiers alone before its key, as a hand presses a modifier before a key.
The modifiers go up after the strokes of the hold that wait and before the report of any other stroke.
The host takes that release between two holds, also when the second one begins while reports of the first one wait.
A lost link forgets a hold, and the releases of a new link end one.
The USB link carries the reports while a host holds it and the radio link otherwise.
A switch between them releases every key on the link that stops carrying while its host stays, and the next link starts with the releases.
The [hold decision record](../../../../docs/adr/keep-a-modifier-down-while-a-contact-holds-the-knob.md) states why a contact holds the modifiers and no time limit does.
One report is in flight at a time, and the next one leaves after the link acknowledges the previous one.
The app drops strokes without a link, and a lost link forgets the waiting reports, so no stale input reaches a host later.
A link that comes up releases every report identifier before any stroke.
The project judges that a host can keep a press whose release a lost link forgot, as after a suspended bus.
A device session has to observe a host that suspends between a press and its release.
The adapter raises a link after every report of the earlier link has left or failed.
An acknowledgement that arrived later would count for the first report of the next link.

## Instrument messages

A layer binds a trigger to a Musical Instrument Digital Interface (MIDI) action, and each layer names one channel from 1 to 16 for its actions.
A relative control change binds to the knob steps alone, and the profile constructor and the record decoder refuse it on any other trigger or on a soft key.
Each step sends one control change whose value carries the count of its strokes, so a quick step of an accelerating layer carries a larger count instead of more messages.
The count clamps to 63, the largest count that all three encodings carry, and a count of zero sends nothing.
Two's complement sends 1 to 63 up and 127 down to 65, and binary offset sends 64 plus the count.
The signed bit encoding sends the count in the low six bits and sets bit 6 for a step down.
A control change with a fixed value, a note, and a program change bind to any trigger and to a soft key.
A note sends its note-on and its note-off in one transition, so the runtime queues the pair together or drops it together.
The [MIDI decision record](../../../../docs/adr/send-relative-control-changes-in-three-encodings-and-notes-as-pairs.md) states why.
The core task passes the packets of each transition to the instrument interface of the USB port, which queues every packet of the transition or none.
A refused set drops at once, so no host and no full queue hold the core.
No session has matched the three encodings with the relative modes of a host.

## Broker dial

A layer binds a knob step or a gesture to the action `Assistant`, which names the event type `clockwise`, `counterclockwise`, or `tap`.
Home Assistant lists the knob as the device `P4 knob` with six digits of its chip address, holding the event entity `Dial` with those three types.
Each binding publishes its event type once for each detent and each tap, and an accelerating layer publishes no more events for a quick step.
A detent ticks the motor as any binding does, and no report reaches the USB host.
An event that finds no connection drops, so the dial never replays a turn that Home Assistant missed.
The [dial decision record](../../../../docs/adr/report-each-detent-and-tap-as-an-event-of-one-home-assistant-entity.md) states why each detent and tap is an event.
A broker comes from the console or `knobctl broker`, and the knob connects to it once the Wi-Fi link is up.

## Tools

The core holds five tools that work without a host: a countdown, a stopwatch, a focus cycle, a wall clock, and `Alarm`.
A countdown runs down from a set time, pauses, and signals once when it reaches zero.
A start after that signal begins again from the set time.
A new set time stops the countdown.
A stopwatch counts up while it runs, keeps its time while it pauses, and returns to zero on a reset.
The focus cycle runs 25 minutes of work and 5 minutes of rest, and every fourth work ends in 15 minutes of rest.
Each phase waits for a start and ends with a signal, and a skip ends it at once.
The wall clock takes the seconds since the Unix epoch and the local offset that a host sets, and it gives the local time of day at a later instant.
Each tool keeps the later instant as its start after a backward instant, so a fault of the clock adds no time to a tool.
The lengths of the focus cycle follow the Pomodoro technique of Francesco Cirillo, which is a project judgment until a session tunes them.
An armed `Alarm` fires on a reading of the wall clock inside its set minute when the previous reading lies before that minute.
It fires at most once for each occurrence of its set minute, so a host time that corrects the clock back after a firing fires nothing more.
Another set time on the same day fires at its own minute.
A host time that corrects the clock into the minute fires, and a first reading after a start inside the minute fires nothing that day.
A correction past the whole minute skips the day as well.
The settings record keeps the set time and the armed flag, and the [daily firing record](../../../../docs/adr/keep-the-alarm-in-the-settings-record-and-fire-it-once-a-day.md) states why.
The motor and the speaker signal a firing as they signal the end of a timer.

## Elapsed time

Elapsed time is the sum of forward differences between timestamps, so a timestamp that moves backward adds none.
A backward timestamp adds no time to the spacing of two steps, so no early step passes the spacing.
After a sample that shows a level change, the knob adapter takes 26 more samples before it pauses.
The samples cover the spacing and one trusted gap, so a backward timestamp across a pause loses no detent.
The side key adapter takes 5 more samples, which cover the hold and one trusted gap.
An adapter counts samples, because a duration that it measures on a disturbed clock can end early.
A forward leap counts toward the spacing, because no sample separates a leap from a pause.
`LongPress`, a tap that waited for a second tap, and the return from a temporary layer complete on elapsed time alone.
The runtime sends a tick every 10 ms so that those three complete without another input.
That period is a project judgment, and it bounds how late they complete.

## Haptics

A step ticks the motor when its layer asks for a tick.
A highlight that moves on the ring menu or on a list ticks the motor too.
The settings choose one of the publisher's three pulses or none.
Each tick carries the strength of the settings in effect, so the vibration values tick with the highlighted strength.
A tick inside a pulse waits for its end, and the ticks that wait share the next pulse.
Every spin ends in a brake and a rest.

## Sound

The sound setting offers off, soft, medium, and loud, and it starts at off.
Each step and each moved highlight that ticks the motor ticks the speaker too, at the loudness of the settings in effect.
The sound values tick with the highlighted loudness, and the highlight of no sound stays silent.
A tick of the speaker needs no tick of the motor, so a hand that turned the vibration off still hears the steps.
The tick is one tone of 2 kHz for 6 ms, which ends before the next detent can step.
The signal of an end is three tones of 2 kHz, each as long as one spin of the motor signal and each with one of its pulses.
The signal plays at the loud value whatever the sound setting, so an end reaches an ear that turned the ticks off.
The signal comes ahead of a tick that waits, and a tick that arrives during the signal makes no sound.
The amplifier and the output path of the codec run while the sound setting is on, so a tick starts without a wait.
With the setting off, the path starts for a signal and stops after its last sample, so the amplifier stays off between two ends.
The [sound decision record](../../../../docs/adr/run-the-output-path-while-a-sound-needs-it-and-signal-an-end-whatever-the-setting.md) states why.
No device session has heard a sound, so each loudness, the pitch, and the start of a signal under a setting of off wait for one.

## Targets

A target is a region of the panel that one contact can choose, and the core owns its shape and its hit test.
A screen draws each target from the layout that the hit test reads, so the drawn region and the hit region can't differ.
The shortest side of a target is 96 pixels, which is 9.2 mm on the panel's 266 pixels per inch.
Android's [accessibility help](https://support.google.com/accessibility/android/answer/7101858) states that a target of 48 by 48 density-independent pixels is about 9 mm on any screen.
The Android [developer guide](https://developer.android.com/guide/topics/ui/accessibility/apps) recommends at least that size for each interactive element.
Success criterion [2.5.8](https://www.w3.org/TR/WCAG22/#target-size-minimum) asks for 24 by 24 CSS pixels, and criterion [2.5.5](https://www.w3.org/TR/WCAG22/#target-size-enhanced) asks for 44 by 44.
Apple's [accessibility guidance](https://developer.apple.com/design/human-interface-guidelines/accessibility) lists a default control size of 44 by 44 points for a watch and 28 by 28 points as the smallest size.
Two targets stay 14 pixels apart, because the Android help asks for 8 density-independent pixels of space, which is 1.27 mm.
The ring holds up to eight round targets around a middle target, the key grid holds six cells in two columns, and a list shows three rows.
A page fills up to five cells with its keys, and the sixth cell holds the change of page.
Apple's [layout guidance](https://developer.apple.com/design/human-interface-guidelines/layout) for a watch permits two buttons with words in a row, so the key grid has two columns.
Both Wear OS accessibility addresses returned no page on 2026-11-16, so no Wear OS source supports these sizes.

## Text

Text comes in four styles of 28, 36, 48, and 112 pixels per em, and digits share one width in each style.
The project assumes that a person reads the panel from 50 cm.
The CSS [reference pixel](https://www.w3.org/TR/css-values-3/#reference-pixel) spans a visual angle of 0.0213 degrees, which is 0.186 mm at that distance.
The body style of 36 pixels is then about 18 CSS pixels, the size that the project uses for body text.
Apple's [typography guidance](https://developer.apple.com/design/human-interface-guidelines/typography) lists a default size of 16 points for a watch and 12 points as the smallest size.
The project converts those sizes at 163 points per inch, which gives 2.5 mm and 1.9 mm, and the smallest style here measures 2.7 mm.
The reading distance is a project judgment until a device session checks it.
A text that exceeds its place takes the next smaller style, and a text too wide for the smallest style ends in three periods.
The canvas records such a cut, and no view of the built-in profile cuts a text.
No label of a host dial or of a gauge that the core accepts cuts a text either.
The tables hold the printable characters from the space to the tilde, and any other character shows as a question mark.

## Screens

Every authored pixel takes black or white ink, and a gray level arises at a faded edge alone.
The layer view shows the icon and the name of the active layer, a mark for its place among the layers, and the level that a host reports.
While no host takes reports, the layer view shows the analog face of the clock in place of a layer that binds no action for Home Assistant.
On that face, knob steps, `Tap`, `Swipe`, `LongPress`, and the `BOOT` key do nothing and tick nothing, and the `PWR` key and `PullDown` open the system list.
A host that comes up brings the layer back, and the layer view names no transport.
A layer that binds an action for Home Assistant keeps its view without a host, because the broker carries that action over the network.
A person asked to see the functions that work and to leave out the ones that can't, as the [hostless home decision](../../../../docs/adr/show-the-clock-in-place-of-the-layers-without-a-host.md) records.
The icon is the one that the layer holds, and a layer without its own icon shows the information icon.
The level shows as an arc along the rim and as a percentage in digits.
The ring menu shows up to eight choices as icons and names the chosen one in the middle.
The choices of the ring menu are the layers of the profile.
The key grid shows the name of its page over its keys and each key as an icon over its name.
The highlighted key shows filled, and the key `More` with a forward arrow fills the sixth cell when the profile holds another page.
A list shows the chosen row filled between the outlines of its neighbors, and the chosen row alone shows its value.
A chosen or held target takes white ink with black content, so the state shows without a gray level.
Each control carries an icon from the pinned outlines and words that name it.
The project read no primary source on icon choice, so the icon of each control is a project judgment.
