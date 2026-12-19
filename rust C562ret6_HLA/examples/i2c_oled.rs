#![no_std]
#![no_main]

use c562::{Error, I2c};
use cortex_m_rt::entry;
use panic_halt as _;

// SSD1306，128x64，PB6=SCL、PB7=SDA。地址为未左移的 7 位值。
const ADDR: u8 = 0x3c;
fn show(bus: &mut I2c) -> Result<(), Error> {
    // 第 1 字节 0x00 表示后面是屏幕命令，0x40 表示后面是像素。
    bus.write(
        ADDR,
        &[
            0x00, 0xae, 0xd5, 0x80, 0xa8, 0x3f, 0xd3, 0, 0x40, 0xa1, 0xc8, 0xda, 0x12, 0x81, 0x7f,
            0xd9, 0xf1, 0xdb, 0x30, 0xa4, 0xa6, 0x8d, 0x14, 0x20, 0x02,
        ],
    )?;
    // 5x7 字形 C 5 6 2，每个像素放大 4 倍。
    let glyphs = [
        [0x3e, 0x41, 0x41, 0x41, 0x22],
        [0x27, 0x45, 0x45, 0x45, 0x39],
        [0x3e, 0x49, 0x49, 0x49, 0x32],
        [0x42, 0x61, 0x51, 0x49, 0x46],
    ];
    for page in 0..8 {
        let mut row = [0u8; 129];
        row[0] = 0x40;
        if (2..6).contains(&page) {
            for (i, glyph) in glyphs.iter().enumerate() {
                for (x, column) in glyph.iter().enumerate() {
                    let pair = (column >> (2 * (page - 2))) & 3;
                    let offset = 1 + 18 + i * 24 + x * 4;
                    row[offset..offset + 4].fill([0, 0x0f, 0xf0, 0xff][pair as usize]);
                }
            }
        }
        bus.write(ADDR, &[0x00, 0xb0 + page, 0, 0x10])?;
        bus.write(ADDR, &row)?;
    }
    bus.write(ADDR, &[0x00, 0xaf])
}

#[entry]
fn main() -> ! {
    let b = c562::init().unwrap();
    let mut bus = c562::i2c1(b.pb6, b.pb7);
    let mut led = b.pa5.led();
    b.time.delay_ms(100);
    while show(&mut bus).is_err() {
        led.toggle();
        b.time.delay_ms(250);
    }
    led.on();
    loop {
        cortex_m::asm::nop();
    }
}
