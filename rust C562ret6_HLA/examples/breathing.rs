#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

#[entry]
fn main() -> ! {
    let b = c562::init().unwrap();
    // PA5 上的板载 LD1 由 TIM1 通道 3 驱动，1 kHz。
    let mut led = b.tim1.pwm_led(b.pa5, 1_000).unwrap();
    loop {
        for duty in (0..=100).chain((1..100).rev()) {
            led.set_percent(duty).unwrap();
            b.time.delay_ms(10);
        }
    }
}
