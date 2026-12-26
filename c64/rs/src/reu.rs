//! REU-adgang fra Rust: de samme DF00-registere som C-siden bruger.
//!
//! REU'en er den eneste vej til data, der er stoerre end 64 KB (se PLAN-C64
//! runde 10 og 17): planer, tiles og kunst boer i REU, og kun den del af
//! terraen som reglerne rører hvert billede ligger i RAM.

/// C64 -> REU
pub const STASH: u8 = 0x90;
/// REU -> C64
pub const FETCH: u8 = 0x91;

/// Compiler-barriere: et volatilt laes kan aldrig omordres i forhold til en
/// volatilt skrivning, praecist som C'ens `__asm__ volatile("" ::: "memory")`.
/// Inline-asm understoettes ikke af mos-c64-none-targeten.
static BARRIER: u8 = 0;

#[inline]
unsafe fn fence()
{
    core::ptr::read_volatile(&BARRIER);
}

#[inline]
unsafe fn p8(a: u16, v: u8)
{
    core::ptr::write_volatile(a as *mut u8, v);
}

#[inline]
unsafe fn p16(a: u16, v: u16)
{
    core::ptr::write_volatile(a as *mut u16, v);
}

/// En overfoersel: `cmd` er STASH eller FETCH, `addr` er 24-bit REU-adresse.
///
/// Skriverekvensen er kopieret fra main.c's `reu()` og mosefolket's video-
/// kode: peger, længde og bank skrives først, kommandoen bagest, med en
/// compiler-fence imellem så skrivningerne ikke flyttes.
pub unsafe fn transfer(cmd: u8, c64: *const u8, addr: u32, len: u16)
{
    unsafe {
        p16(0xDF02, c64 as u16);
        p16(0xDF04, addr as u16);
        p8(0xDF06, (addr >> 16) as u8);
        p16(0xDF07, len);
        p8(0xDF0A, 0);
        fence();
        p8(0xDF01, cmd);
        fence();
    }
}

#[inline]
pub unsafe fn stash(addr: u32, src: *const u8, len: u16)
{
    transfer(STASH, src, addr, len);
}

#[inline]
pub unsafe fn fetch(addr: u32, dst: *mut u8, len: u16)
{
    transfer(FETCH, dst, addr, len);
}

/// Round-trip-sonde: gem et mønster i REU bank 0, haent det tilbage, tel
/// forkerte byte. Returnerer 0 naar alt er med.
#[no_mangle]
pub extern "C" fn r_reu_test() -> u16
{
    unsafe {
        let pat = [1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 240];
        let mut buf = [0u8; 16];
        stash(0, pat.as_ptr(), 16);
        fetch(0, buf.as_mut_ptr(), 16);
        let mut bad = 0u16;
        for i in 0..16 {
            if buf[i] != pat[i] {
                bad += 1;
            }
        }
        bad
    }
}