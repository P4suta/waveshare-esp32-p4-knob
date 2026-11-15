# Interaction rules

The rules below bind the input code in `crates/device-core`.
The Web Content Accessibility Guidelines address web content, and the project adopts the cited criteria for the device as its own policy.

## Knob

The knob decoder emits one step per detent, as the [knob decision record](../../../../docs/adr/decode-knob-steps-from-timestamped-switch-samples.md) describes.
The knob has no push switch, so a tap on the panel takes the role that a push has on other knobs.

## Contact gestures

The gesture recognizer classifies the contacts of one finger on the round panel.
A contact that begins outside the round panel completes nothing.
`Tap` completes when the finger lifts, and a contact that moves away first completes nothing.
That rule follows the up-event option of [Pointer Cancellation](https://www.w3.org/TR/WCAG22/#pointer-cancellation).
A resting contact becomes `LongPress` after 500 ms.
Apple's [`minimumPressDuration`](https://developer.apple.com/documentation/uikit/uilongpressgesturerecognizer/minimumpressduration) defaults to 0.5 seconds.
The Android [`ViewConfiguration`](https://github.com/aosp-mirror/platform_frameworks_base/blob/8b948e548b782592ae280a3cd9a91798afe6df9d/core/java/android/view/ViewConfiguration.java) source defaults to 400 ms.
`LongPress` completes while the finger still rests, so its action has to be one that the next input can dismiss.
A contact rests while it stays within 16 pixels of its first point, which is about 1.5 mm on the panel's 266 pixels per inch.
Apple's [`allowableMovement`](https://developer.apple.com/documentation/uikit/uilongpressgesturerecognizer/allowablemovement) defaults to 10 points, and the Android source uses 8 density-independent pixels.
`DoubleTap` needs its second contact between 40 ms and 300 ms after the first tap and within 166 pixels of it.
The Android source uses 40 ms, 300 ms, and 100 density-independent pixels for those three limits.
A tap waits for that window when the active layer binds `DoubleTap`, and it completes at once otherwise.
`Swipe` needs 80 pixels of travel along one axis.
No primary source gives that distance, so it stays a project judgment until a device session tunes it.
[Pointer Gestures](https://www.w3.org/TR/WCAG22/#pointer-gestures) asks for an alternative to every path gesture, so each `Swipe` binding needs a second route through a tap or the menu.

## Modifier contact

A contact that rests while the knob turns selects the second set of knob bindings of the layer.
The recognizer then treats the contact as consumed, and it completes no gesture when the finger lifts.

## Reports

A stroke is one press report that the report pump follows at once with the release of the same identifier.
Equal strokes in a row share one queue slot up to a limit, and the pump drops and counts a stroke without room.
