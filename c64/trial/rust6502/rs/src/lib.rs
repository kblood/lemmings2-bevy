#![no_std]
/// Proof of concept: same rules code must run on the PC and on the 6502. Replaced by real rules
/// as they are moved over.
#[no_mangle]
pub extern "C" fn tick(x: u16) -> u16 { x.wrapping_add(7) }

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }
