#![no_std]
#![no_main]

use core::fmt::Write;
use cortex_m_rt::entry;
use panic_halt as _;

#[entry]
fn main() -> ! {
    let b = c562::init().unwrap();
    // PA0 (A0) 接电位器中间脚，两端接 GND、3.3 V。按实际 VREF+ 修改 3300。
    let mut uart = c562::uart2(b.pa2, b.pa3, 115_200).unwrap();
    let mut pin = b.pa0.analog();
    let mut adc = match b.adc1.open() {
        Ok(adc) => adc,
        Err(e) => loop {
            writeln!(uart, "ADC init: {e:?}\r").unwrap();
            b.time.delay_ms(1000);
        },
    };
    loop {
        match adc.read_mv(&mut pin, 3300) {
            Ok(mv) => writeln!(uart, "PA0 = {mv} mV\r").unwrap(),
            Err(e) => writeln!(uart, "ADC: {e:?}\r").unwrap(),
        }
        b.time.delay_ms(250);
    }
}
