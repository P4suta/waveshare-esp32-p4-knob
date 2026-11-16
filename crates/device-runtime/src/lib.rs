//! The tasks that the device runs, behind the ports of its peripherals.
//!
//! The firmware and the host tests call the same [`run`], so the tests execute the production composition.
#![no_std]

pub mod board;
mod controller;
mod display;
mod motor;
mod pace;
pub mod ports;
mod serial;
pub mod slots;
mod state;
mod store;
mod tasks;

pub use tasks::run;
