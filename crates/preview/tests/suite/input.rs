use device_core::input::contact::Point;
use device_preview::{
    board::Turn,
    input::{MOST_CATCH_UP_US, MOST_DETENTS, WHEEL_PER_DETENT, Wheel, catch_up_us, point},
};

#[test]
fn a_whole_wheel_unit_turns_one_detent_and_up_is_clockwise() {
    let mut wheel = Wheel::default();
    assert_eq!(wheel.turn(WHEEL_PER_DETENT), Some((Turn::Clockwise, 1)));
    assert_eq!(
        wheel.turn(-WHEEL_PER_DETENT),
        Some((Turn::Counterclockwise, 1))
    );
    assert_eq!(
        wheel.turn(3.0 * WHEEL_PER_DETENT),
        Some((Turn::Clockwise, 3))
    );
    assert_eq!(wheel.turn(0.0), None);
}

#[test]
fn small_movements_add_up_to_a_detent_and_keep_their_rest() {
    let mut wheel = Wheel::default();
    assert_eq!(wheel.turn(0.4), None);
    assert_eq!(wheel.turn(0.4), None);
    assert_eq!(wheel.turn(0.4), Some((Turn::Clockwise, 1)));
    assert_eq!(wheel.turn(0.7), None);
    assert_eq!(wheel.turn(0.2), Some((Turn::Clockwise, 1)));
}

#[test]
fn a_movement_back_takes_from_the_rest_before_it_turns() {
    let mut wheel = Wheel::default();
    assert_eq!(wheel.turn(0.6), None);
    assert_eq!(wheel.turn(-0.6), None);
    assert_eq!(wheel.turn(-0.6), None);
    assert_eq!(wheel.turn(-0.6), Some((Turn::Counterclockwise, 1)));
}

#[test]
fn a_flick_turns_the_most_detents_of_one_update_and_loses_its_surplus() {
    let mut wheel = Wheel::default();
    assert_eq!(wheel.turn(100.0), Some((Turn::Clockwise, MOST_DETENTS)));
    assert_eq!(wheel.turn(0.9), None);
    assert_eq!(
        wheel.turn(-100.0),
        Some((Turn::Counterclockwise, MOST_DETENTS))
    );
    assert_eq!(wheel.turn(-0.9), None);
}

#[test]
fn a_movement_that_holds_no_number_turns_nothing_and_clears_the_rest() {
    for movement in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut wheel = Wheel::default();
        assert_eq!(wheel.turn(0.9), None);
        assert_eq!(wheel.turn(movement), None);
        assert_eq!(wheel.turn(0.9), None);
    }
}

#[test]
fn a_window_position_names_the_panel_point_under_it() {
    assert_eq!(point(0.0, 0.0), Some(Point { x: 0, y: 0 }));
    assert_eq!(point(233.4, 100.9), Some(Point { x: 233, y: 100 }));
    assert_eq!(point(465.9, 465.9), Some(Point { x: 465, y: 465 }));
}

#[test]
fn a_position_past_the_panel_names_no_point() {
    for (x, y) in [
        (466.0, 0.0),
        (0.0, 466.0),
        (-0.1, 5.0),
        (5.0, -0.1),
        (f32::NAN, 5.0),
        (5.0, f32::INFINITY),
    ] {
        assert_eq!(point(x, y), None, "{x} {y}");
    }
}

#[test]
fn the_bench_clock_catches_up_within_its_limit_and_never_runs_back() {
    assert_eq!(catch_up_us(1_000_000, 1_016_667), 16_667);
    assert_eq!(catch_up_us(1_000_000, 1_000_000), 0);
    assert_eq!(catch_up_us(1_000_000, 900_000), 0);
    assert_eq!(catch_up_us(1_000_000, 6_000_000), MOST_CATCH_UP_US);
    assert_eq!(catch_up_us(0, MOST_CATCH_UP_US), MOST_CATCH_UP_US);
}
