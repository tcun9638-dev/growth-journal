//! STM32C562RET6 基础驱动。默认按复位时钟运行，TIM2 用作公共微秒计时器。
#![no_std]
#![deny(unsafe_code)]

#[cfg(test)]
extern crate std;
#[cfg(not(any(test, all(target_arch = "arm", target_os = "none"))))]
compile_error!("请在工程目录使用 cargo build，电脑测试请用 cargo test-pc。");

mod adc;
mod gpio;
mod i2c;
#[allow(unsafe_code)]
mod io;
mod pwm;
#[rustfmt::skip]
mod regs;
mod spi;
mod time;
mod uart;

pub use adc::{Adc, Adc1, Analog};
pub use gpio::{Button, Input, Led, Level, Output, Pin, Pull, UserPin};
pub use i2c::{i2c1, I2c};
pub use pwm::{Pwm, Tim1};
pub use spi::{spi1, Mode, Spi, MODE_0, MODE_1, MODE_2, MODE_3};
pub use time::{Periodic, Time};
pub use uart::{uart2, Uart};

use core::sync::atomic::{AtomicBool, Ordering};
use regs::rcc;

pub const CLOCK_HZ: u32 = 48_000_000;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    AlreadyTaken,
    Clock,
    InvalidBaud,
    InvalidFrequency,
    InvalidDuty,
    InvalidAddress,
    EmptyTransfer,
    Timeout,
    Serial,
    Overrun,
    Bus,
    Nack,
    ArbitrationLost,
}

// 每个引脚只发放一次。PA13/14 留给 SWD，PC13 仅提供输入，保留晶振脚。
macro_rules! pins {
    ($($name:ident: $port:literal, $number:literal;)*) => {
        pub struct Board {
            $(pub $name: Pin<$port, $number>,)*
            pub pc13: UserPin,
            pub time: Time,
            pub tim1: Tim1,
            pub adc1: Adc1,
        }
        impl Board {
            fn new() -> Self {
                Self { $($name: Pin(()),)* pc13: UserPin(()), time: Time(()),
                       tim1: Tim1(()), adc1: Adc1(()) }
            }
        }
    }
}
pins! {
    pa0: 0,0; pa1: 0,1; pa2: 0,2; pa3: 0,3; pa4: 0,4; pa5: 0,5; pa6: 0,6; pa7: 0,7;
    pa8: 0,8; pa9: 0,9; pa10: 0,10; pa11: 0,11; pa12: 0,12; pa15: 0,15;
    pb0: 1,0; pb1: 1,1; pb2: 1,2; pb3: 1,3; pb4: 1,4; pb5: 1,5; pb6: 1,6; pb7: 1,7;
    pb8: 1,8; pb9: 1,9; pb10: 1,10; pb12: 1,12; pb13: 1,13; pb14: 1,14; pb15: 1,15;
    pc0: 2,0; pc1: 2,1; pc2: 2,2; pc3: 2,3; pc4: 2,4; pc5: 2,5; pc6: 2,6; pc7: 2,7;
    pc8: 2,8; pc9: 2,9; pc10: 2,10; pc11: 2,11; pc12: 2,12;
}

/// 上电后调用一次。从独立固件复位入口启动，不接管其他工程已修改的时钟树。
pub fn init() -> Result<Board, Error> {
    static TAKEN: AtomicBool = AtomicBool::new(false);
    if TAKEN.swap(true, Ordering::AcqRel) {
        return Err(Error::AlreadyTaken);
    }
    if rcc::CFGR1.read() & (rcc::SW | rcc::SWS) != 0
        || rcc::CFGR2.read() & (rcc::HPRE | rcc::PPRE1 | rcc::PPRE2) != 0
    {
        return Err(Error::Clock);
    }
    rcc::AHB2ENR.enable(rcc::GPIOAEN | rcc::GPIOBEN | rcc::GPIOCEN);
    time::start()?;
    Ok(Board::new())
}

#[cfg(test)]
#[test]
fn one_board_and_a_running_microsecond_clock() {
    io::mock::clear();
    let board = init().unwrap();
    assert_eq!(regs::tim2::PSC.read(), 47);
    assert_eq!(regs::tim2::ARR.read(), u32::MAX);
    assert_ne!(board.time.micros(), board.time.micros());
    assert!(matches!(init(), Err(Error::AlreadyTaken)));
}
