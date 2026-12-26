#![no_std]
//! Reglerne fra `l2-sim`, som C-programmet kalder. Ét level ad gangen.
//! Terræn-designet er låst (PLAN-C64 runde 10 og 17): planer og kunst i REU,
//! kun den aktive del i RAM. Indtil den delte kerne kompilerer lever
//! der konstanter, så skallen kan bygges.

pub mod reu;

#[no_mangle]
pub extern "C" fn r_passes() -> u16 { 4 }

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }
