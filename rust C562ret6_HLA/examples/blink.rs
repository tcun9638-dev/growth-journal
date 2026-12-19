#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

#[entry]
fn main() -> ! {
    let b = c562::init().unwrap();
    let mut led = b.pa5.led();
    loop {
        b.time.delay_ms(500);
        led.toggle();
    }
}
