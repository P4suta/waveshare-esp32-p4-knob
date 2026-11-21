use core::f64::consts::TAU;

use device_core::angle::{Angle, Sweep};

#[test]
fn an_angle_wraps_around_one_turn() {
    assert_eq!(Angle::TOP.value(), 0);
    assert_eq!(Angle::steps(1).value(), 1);
    assert_eq!(Angle::steps(4096), Angle::TOP);
    assert_eq!(Angle::steps(-1).value(), 4095);
    assert_eq!(Angle::steps(i32::MIN).value(), 0);
    assert_eq!(Angle::steps(i32::MAX).value(), 4095);
    for (degrees, steps) in [
        (0, 0),
        (45, 512),
        (90, 1024),
        (225, 2560),
        (360, 0),
        (-90, 3072),
        (1, 11),
        (359, 4085),
        (i32::MAX, 1445),
    ] {
        assert_eq!(Angle::degrees(degrees).value(), steps, "{degrees}");
    }
}

#[test]
fn a_direction_is_the_unit_vector_clockwise_from_the_top() {
    assert_eq!(Angle::UNIT, 16_384);
    assert_eq!(Angle::TOP.direction(), (0, -16_384));
    assert_eq!(Angle::degrees(90).direction(), (16_384, 0));
    assert_eq!(Angle::degrees(180).direction(), (0, 16_384));
    assert_eq!(Angle::degrees(270).direction(), (-16_384, 0));
    assert_eq!(Angle::degrees(45).direction(), (11_585, -11_585));
    for steps in 0..i32::from(Angle::TURN) {
        let turn = f64::from(steps) / f64::from(Angle::TURN) * TAU;
        let (across, down) = Angle::steps(steps).direction();
        assert!(
            (f64::from(across) - turn.sin() * 16_384.0).abs() <= 1.0,
            "{steps}"
        );
        assert!(
            (f64::from(down) + turn.cos() * 16_384.0).abs() <= 1.0,
            "{steps}"
        );
    }
}

#[test]
fn a_sweep_stays_between_none_and_one_turn() {
    assert_eq!(Sweep::NONE.value(), 0);
    assert_eq!(Sweep::TURN.value(), 4096);
    assert_eq!(Sweep::steps(-5), Sweep::NONE);
    assert_eq!(Sweep::steps(700).value(), 700);
    assert_eq!(Sweep::steps(9_000), Sweep::TURN);
    assert_eq!(Sweep::degrees(270).value(), 3072);
    assert_eq!(Sweep::degrees(360), Sweep::TURN);
    assert_eq!(Sweep::degrees(720), Sweep::TURN);
    assert_eq!(Sweep::degrees(-1), Sweep::NONE);
    assert_eq!(
        Angle::degrees(270).after(Sweep::degrees(180)),
        Angle::degrees(90)
    );
    assert_eq!(Angle::degrees(10).after(Sweep::TURN), Angle::degrees(10));
    assert_eq!(
        Angle::degrees(10).after(Sweep::degrees(90)),
        Angle::degrees(100),
        "a quarter turn moves the angle clockwise"
    );
}
