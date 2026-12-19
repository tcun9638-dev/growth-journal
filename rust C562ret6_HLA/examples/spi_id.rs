#![no_std]
#![no_main]

use core::fmt::Write;
use cortex_m_rt::entry;
use panic_halt as _;

#[entry]
fn main() -> ! {
    let b = c562::init().unwrap();
    // 外接 3.3 V SPI Flash，仅发送读取 JEDEC ID 的命令。
    let mut uart = c562::uart2(b.pa2, b.pa3, 115_200).unwrap();
    let mut cs = b.pa4.output(c562::Level::High);
    let mut spi = c562::spi1(b.pa5, b.pa6, b.pa7, 2_000_000, c562::MODE_0).unwrap();
    loop {
        let mut data = [0x9f, 0, 0, 0];
        match spi.with_cs(&mut cs, |s| s.transfer_in_place(&mut data)) {
            Ok(()) => writeln!(
                uart,
                "JEDEC: {:02X} {:02X} {:02X}\r",
                data[1], data[2], data[3]
            )
            .unwrap(),
            Err(e) => writeln!(uart, "SPI: {e:?}\r").unwrap(),
        }
        b.time.delay_ms(1000);
    }
}
