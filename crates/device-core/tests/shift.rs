use device_core::shift::Shift;

#[test]
fn the_path_starts_at_the_middle_and_takes_each_point_within_two_pixels_once() {
    assert_eq!(Shift::PATH[0], Shift::MIDDLE);
    assert_eq!((Shift::MIDDLE.x(), Shift::MIDDLE.y()), (0, 0));
    let mut seen = Vec::new();
    for shift in Shift::PATH {
        assert!(
            shift.x().abs() <= 2 && shift.y().abs() <= 2,
            "{shift:?} lies past two pixels"
        );
        assert!(!seen.contains(&shift), "{shift:?} comes twice");
        seen.push(shift);
    }
    assert_eq!(seen.len(), 25);
}

#[test]
fn each_step_of_the_closed_path_moves_each_axis_by_one_pixel_at_most() {
    for (index, shift) in Shift::PATH.iter().enumerate() {
        let next = Shift::PATH[(index + 1) % Shift::PATH.len()];
        let (x, y) = (next.x() - shift.x(), next.y() - shift.y());
        assert!(
            x.abs() <= 1 && y.abs() <= 1 && (x, y) != (0, 0),
            "{shift:?} to {next:?}"
        );
    }
}

#[test]
fn the_offset_steps_once_a_minute_of_forward_time_and_starts_again_after_the_path() {
    let minute = Shift::STEP_US;
    assert_eq!(minute, 60_000_000);
    assert_eq!(Shift::after(0), Shift::PATH[0]);
    assert_eq!(Shift::after(minute - 1), Shift::PATH[0]);
    assert_eq!(Shift::after(minute), Shift::PATH[1]);
    assert_eq!(Shift::after(24 * minute), Shift::PATH[24]);
    assert_eq!(Shift::after(25 * minute), Shift::PATH[0]);
    assert!(Shift::PATH.contains(&Shift::after(u64::MAX)));
}
