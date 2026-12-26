#![no_std]
//! Reglerne fra `l2-sim`, som C-programmet kalder. Ét level ad gangen.
//! Terræn-designet er låst (PLAN-C64 runde 10 og 17): planer og kunst i REU,
//! kun den aktive del i RAM. Indtil den delte kerne kompilerer lever
//! der konstanter, så skallen kan bygges.

pub mod reu;

#[no_mangle]
pub extern "C" fn r_passes() -> u16 { 4 }

/// Sonde: beviser at den delte kerne kompileres ind.
#[no_mangle]
pub extern "C" fn r_plane() -> u16 { l2_sim::terrain::PLANE as u16 }

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }

/* ---- Heap: en bump-allokator i det ledige RAM-omraade ---- */

use core::alloc::{GlobalAlloc, Layout};

/// Starter i $5800 og vokser op til $8C00 (skerm B): 13 KB.
const HEAP_START: u16 = 0x5800;
const HEAP_END: u16 = 0x8C00;

struct Bump;

static mut CUR: u16 = HEAP_START;

unsafe impl GlobalAlloc for Bump
{
    unsafe fn alloc(&self, l: Layout) -> *mut u8
    {
        let size = (l.size() + l.align() - 1) as u32;
        let cur = CUR as u32;
        let start = (cur + l.align() as u32 - 1) & !(l.align() as u32 - 1);
        if start + size > HEAP_END as u32 {
            return core::ptr::null_mut();
        }
        CUR = (start + size) as u16;
        start as *mut u8
    }

    unsafe fn dealloc(&self, _p: *mut u8, _l: Layout)
    {
        /* bump: intet gendannes */
    }
}

#[global_allocator]
static ALLOC: Bump = Bump;
