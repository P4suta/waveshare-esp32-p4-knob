use xtask::probe::{
    DEVICE_STATUSES, DeviceFault, DeviceObservation, device_settled, device_verdict,
};

const FUTURE_BOUND: u32 = 4096;

const COMPLETE: &str = "\
ESP-ROM:esp32p4-eco5-20250219
I (391) main_task: Calling app_main()
knob started boot_key_high=true power_key_high=false usb=false guard=true store=true stream=true
knob future bytes=2104
knob status reads=2950 waits=2 lost=0 main_stack_free=31200
knob status reads=4950 waits=3 lost=0 main_stack_free=30800
knob status reads=6950 waits=4 lost=0 main_stack_free=30776
";

fn replacing(line: &str, replacement: &str) -> String {
    assert!(COMPLETE.contains(line), "{line}");
    COMPLETE.replace(line, replacement)
}

fn without(line: &str) -> String {
    replacing(&format!("{line}\n"), "")
}

#[test]
fn a_complete_transcript_yields_the_observation() {
    assert_eq!(DEVICE_STATUSES, 3);
    assert_eq!(
        device_verdict(COMPLETE, FUTURE_BOUND),
        Ok(DeviceObservation {
            future_bytes: 2104,
            reads: 6950,
            waits: 4,
            main_stack_free: 30776,
            boot_key_high: true,
            power_key_high: false,
            usb_started: false,
            guard_started: true,
            store_opened: true,
        })
    );
}

#[test]
fn a_transcript_settles_with_its_last_status_or_a_crash() {
    assert!(device_settled(COMPLETE));
    assert!(!device_settled(&without(
        "knob status reads=6950 waits=4 lost=0 main_stack_free=30776"
    )));
    assert!(!device_settled(""));
    assert!(device_settled(
        "knob started boot_key_high=true power_key_high=false usb=false guard=true store=true stream=true\nGuru Meditation Error: Core 0 panic'ed\n"
    ));
}

#[test]
fn a_crash_fails_before_any_other_fault() {
    let crashed = format!("{COMPLETE}abort() was called at PC 0x4ff00000 on core 0\n");
    assert_eq!(
        device_verdict(&crashed, FUTURE_BOUND),
        Err(DeviceFault::Crashed(
            "abort() was called at PC 0x4ff00000 on core 0".to_owned()
        ))
    );
}

#[test]
fn a_program_that_never_started_fails() {
    assert_eq!(
        device_verdict(
            &without(
                "knob started boot_key_high=true power_key_high=false usb=false guard=true store=true stream=true"
            ),
            FUTURE_BOUND
        ),
        Err(DeviceFault::NeverStarted)
    );
    assert_eq!(
        device_verdict(
            &replacing("boot_key_high=true", "boot_key_high=7"),
            FUTURE_BOUND
        ),
        Err(DeviceFault::NeverStarted)
    );
    assert_eq!(
        device_verdict(&replacing(" usb=false", ""), FUTURE_BOUND),
        Err(DeviceFault::NeverStarted),
        "the start has to state whether the USB port started"
    );
    assert_eq!(
        device_verdict(&replacing(" guard=true", ""), FUTURE_BOUND),
        Err(DeviceFault::NeverStarted),
        "the start has to state whether the guard of the system timer started"
    );
    assert_eq!(
        device_verdict(&replacing(" store=true", ""), FUTURE_BOUND),
        Err(DeviceFault::NeverStarted),
        "the start has to state whether the settings store opened"
    );
    assert_eq!(
        device_verdict(&replacing(" stream=true", ""), FUTURE_BOUND),
        Err(DeviceFault::NeverStarted),
        "the start has to state whether the stream of the speaker started"
    );
    assert_eq!(
        device_verdict(&replacing("usb=false", "usb=true"), FUTURE_BOUND)
            .map(|observation| observation.usb_started),
        Ok(true)
    );
}

#[test]
fn a_stream_that_never_started_fails() {
    assert_eq!(
        device_verdict(&replacing("stream=true", "stream=false"), FUTURE_BOUND),
        Err(DeviceFault::NoStream)
    );
    assert_eq!(
        device_verdict(
            &replacing("stream=true", "stream=false").replace("bytes=2104", "bytes=4097"),
            FUTURE_BOUND
        ),
        Err(DeviceFault::NoStream),
        "a stream that stands still fails before the size of the future"
    );
}

#[test]
fn a_future_over_its_bound_fails() {
    assert_eq!(
        device_verdict(&without("knob future bytes=2104"), FUTURE_BOUND),
        Err(DeviceFault::NoFuture)
    );
    assert_eq!(
        device_verdict(&replacing("bytes=2104", "bytes=4097"), FUTURE_BOUND),
        Err(DeviceFault::Future {
            bytes: 4097,
            bound: FUTURE_BOUND
        })
    );
    assert!(device_verdict(&replacing("bytes=2104", "bytes=4096"), FUTURE_BOUND).is_ok());
}

#[test]
fn too_few_status_statements_fail() {
    assert_eq!(
        device_verdict(
            &without("knob status reads=6950 waits=4 lost=0 main_stack_free=30776"),
            FUTURE_BOUND
        ),
        Err(DeviceFault::FewStatuses { seen: 2 })
    );
    assert_eq!(
        device_verdict(
            &replacing("reads=4950 waits=3", "reads=x waits=3"),
            FUTURE_BOUND
        ),
        Err(DeviceFault::FewStatuses { seen: 2 })
    );
    assert_eq!(
        device_verdict(&replacing(" main_stack_free=30800", ""), FUTURE_BOUND),
        Err(DeviceFault::FewStatuses { seen: 2 })
    );
}

#[test]
fn a_read_count_that_stands_still_fails() {
    assert_eq!(
        device_verdict(&replacing("reads=6950", "reads=4950"), FUTURE_BOUND),
        Err(DeviceFault::ReadsStandStill {
            earlier: 4950,
            later: 4950
        })
    );
    assert_eq!(
        device_verdict(&replacing("reads=4950", "reads=2949"), FUTURE_BOUND),
        Err(DeviceFault::ReadsStandStill {
            earlier: 2950,
            later: 2949
        })
    );
}

#[test]
fn a_wait_count_that_stands_still_fails() {
    let still = replacing("waits=3", "waits=2").replace("waits=4", "waits=2");
    assert_eq!(
        device_verdict(&still, FUTURE_BOUND),
        Err(DeviceFault::WaitsStandStill { first: 2, last: 2 })
    );
    assert!(
        device_verdict(&replacing("waits=3", "waits=2"), FUTURE_BOUND).is_ok(),
        "one status between two waits of the tasks shows no stand still"
    );
}
