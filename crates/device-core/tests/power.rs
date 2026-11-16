use device_core::power::StateOfCharge;

#[test]
fn a_state_of_charge_takes_every_percentage_up_to_one_hundred_and_refuses_past_it() {
    for percent in 0..=100 {
        assert_eq!(
            StateOfCharge::new(percent).map(StateOfCharge::percent),
            Some(percent)
        );
    }
    for percent in 101..=u8::MAX {
        assert_eq!(StateOfCharge::new(percent), None, "{percent}");
    }
}
