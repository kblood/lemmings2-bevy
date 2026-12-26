#![no_std]
//! Reglerne fra `l2-sim`, som C-programmet kalder. Ét level ad gangen.
//! Indtil terrænmotoren er valgt (REU eller mindre kort) leveres konstanter, så skallen kan bygges.

#[no_mangle]
pub extern "C" fn r_passes() -> u16 { 4 }

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }
