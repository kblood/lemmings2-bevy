#![no_std]
//! Reglerne fra `l2-sim`, som C-programmet kalder. Ét level ad gangen.
//! Indtil da: én værdi fra simen, så kæden pc-regler → 6502 eribt bevist.

use l2_sim::PER_PASS;

#[no_mangle]
pub extern "C" fn r_passes() -> u16 { PER_PASS as u16 }

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }
