#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

#[entry]
fn main() -> ! {
    let b = c562::init().unwrap();
    // 通过 ST-LINK 的虚拟串口打开 115200、8N1。
    let mut uart = c562::uart2(b.pa2, b.pa3, 115_200).unwrap();
    let mut led = b.pa5.led();
    uart.print("C562 ready. Type a byte.\r\n").unwrap();
    loop {
        match uart.read_byte(1000) {
            Ok(ch) => {
                uart.write(&[ch]).unwrap();
                led.toggle();
            }
            Err(c562::Error::Timeout) => {}
            Err(_) => led.off(),
        }
    }
}
