#![no_std]
#![no_main]

use c562::{Level, Pull};
use cortex_m_rt::entry;
use panic_halt as _;

#[entry]
fn main() -> ! {
    let b = c562::init().unwrap();
    // 外接 PB13 按键接地，PB14 输出跟随按键，PB15 独立闪烁。
    let key = b.pb13.input(Pull::Up);
    let mut led2 = b.pb14.output(Level::Low);
    let mut led3 = b.pb15.output(Level::Low);
    let mut timer = b.time.every_ms(500).unwrap();
    loop {
        led2.set(if key.is_low() {
            Level::High
        } else {
            Level::Low
        });
        if timer.ready() {
            led3.toggle();
        }
        b.time.delay_ms(1);
    }
}
