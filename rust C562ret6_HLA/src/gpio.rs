use crate::{regs::gpio::*, time::now};
use core::convert::Infallible;
use embedded_hal::digital;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Low,
    High,
}
#[derive(Debug, Clone, Copy)]
pub enum Pull {
    None = 0,
    Up = 1,
    Down = 2,
}

/// 不实现 Clone / Copy，每个引脚只能分配给一个功能。
pub struct Pin<const P: usize, const N: u8>(pub(crate) ());
pub struct UserPin(pub(crate) ());
pub struct Input {
    port: usize,
    mask: u32,
}
pub struct Output {
    port: usize,
    mask: u32,
}
/// 高电平点亮的 LED，与通用输出共享实现。
pub type Led = Output;

impl<const P: usize, const N: u8> Pin<P, N> {
    fn configure(self, mode: u32, pull: Pull, open_drain: bool, speed: u32) {
        let shift = N * 2;
        PUPDR[P].update(3 << shift, (pull as u32) << shift);
        OTYPER[P].update(1 << N, (open_drain as u32) << N);
        OSPEEDR[P].update(3 << shift, speed << shift);
        MODER[P].update(3 << shift, mode << shift);
    }
    pub(crate) fn alternate(self, af: u32, open_drain: bool) {
        let reg = if N < 8 { AFRL[P] } else { AFRH[P] };
        let shift = 4 * (N % 8);
        reg.update(0xf << shift, af << shift);
        self.configure(2, Pull::None, open_drain, 2);
    }
    pub(crate) fn into_analog_input(self) {
        self.configure(3, Pull::None, false, 0);
    }
    pub fn output(self, initial: Level) -> Output {
        let mut pin = Output {
            port: P,
            mask: 1 << N,
        };
        pin.set(initial); // 先设置输出锁存，再切换方向，避免初始化毛刺。
        self.configure(1, Pull::None, false, 0);
        pin
    }
    pub fn input(self, pull: Pull) -> Input {
        self.configure(0, pull, false, 0);
        Input {
            port: P,
            mask: 1 << N,
        }
    }
    pub fn led(self) -> Led {
        self.output(Level::High)
    }
    /// 按下时接地的普通外接按键，自动打开内部上拉。
    pub fn button_active_low(self) -> Button {
        Button::new(self.input(Pull::Up), Level::Low)
    }
}

impl UserPin {
    /// 只允许将板载 B1 的 PC13 用作输入。
    pub fn input(self, pull: Pull) -> Input {
        Pin::<2, 13>(()).input(pull)
    }
    pub fn button(self) -> Button {
        Button::new(self.input(Pull::Down), Level::High)
    }
}

impl Output {
    pub fn high(&mut self) {
        BSRR[self.port].write(self.mask);
    }
    pub fn low(&mut self) {
        BSRR[self.port].write(self.mask << 16);
    }
    pub fn on(&mut self) {
        self.high();
    }
    pub fn off(&mut self) {
        self.low();
    }
    pub fn set(&mut self, level: Level) {
        match level {
            Level::High => self.high(),
            Level::Low => self.low(),
        }
    }
    /// 读取输出锁存值，不能判断外接 LED 是否真的发光。
    pub fn is_on(&self) -> bool {
        ODR[self.port].read() & self.mask != 0
    }
    pub fn toggle(&mut self) {
        if self.is_on() {
            self.low();
        } else {
            self.high();
        }
    }
}
impl Input {
    pub fn is_high(&self) -> bool {
        IDR[self.port].read() & self.mask != 0
    }
    pub fn is_low(&self) -> bool {
        !self.is_high()
    }
}

impl digital::ErrorType for Input {
    type Error = Infallible;
}
impl digital::InputPin for Input {
    fn is_high(&mut self) -> Result<bool, Infallible> {
        Ok(Input::is_high(self))
    }
    fn is_low(&mut self) -> Result<bool, Infallible> {
        Ok(Input::is_low(self))
    }
}
impl digital::ErrorType for Output {
    type Error = Infallible;
}
impl digital::OutputPin for Output {
    fn set_low(&mut self) -> Result<(), Infallible> {
        self.low();
        Ok(())
    }
    fn set_high(&mut self) -> Result<(), Infallible> {
        self.high();
        Ok(())
    }
}
impl digital::StatefulOutputPin for Output {
    fn is_set_high(&mut self) -> Result<bool, Infallible> {
        Ok(self.is_on())
    }
    fn is_set_low(&mut self) -> Result<bool, Infallible> {
        Ok(!self.is_on())
    }
}

pub struct Button {
    pin: Input,
    active: Level,
    last_change: u32,
    candidate: bool,
    stable: bool,
}
impl Button {
    pub fn new(pin: Input, active: Level) -> Self {
        Self {
            pin,
            active,
            last_change: now(),
            candidate: false,
            stable: false,
        }
    }
    /// 即时电平，未消抖。
    pub fn is_down(&self) -> bool {
        self.pin.is_high() == (self.active == Level::High)
    }
    /// 每隔 1~5 ms 轮询。读数连续稳定 20 ms 后，每次按下只返回一次 true。
    pub fn pressed(&mut self) -> bool {
        let raw = self.is_down();
        let t = now();
        if raw != self.candidate {
            self.candidate = raw;
            self.last_change = t;
        } else if raw != self.stable && t.wrapping_sub(self.last_change) >= 20_000 {
            self.stable = raw;
            return raw;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{io::mock, regs::tim2, Board};
    #[test]
    fn led_only_changes_pa5() {
        mock::clear();
        MODER[0].write(u32::MAX);
        let mut led = Board::new().pa5.led();
        assert_eq!(MODER[0].read(), u32::MAX ^ (2 << 10));
        ODR[0].write(32);
        assert!(led.is_on());
        led.toggle();
        assert_eq!(BSRR[0].writes(), [32, 32 << 16]);
    }
    #[test]
    fn contact_bounce_and_hold_emit_one_event() {
        mock::clear();
        tim2::CNT.feed(&[
            0, 1000, 2000, 3000, 22_999, 23_000, 80_000, 100_000, 120_000, 130_000, 150_000,
        ]);
        let h = 1 << 13;
        IDR[2].feed(&[h, 0, h, h, h, h, 0, 0, h, h]);
        let mut b = Board::new().pc13.button();
        assert_eq!(MODER[2].read() & (3 << 26), 0);
        let events: [bool; 10] = core::array::from_fn(|_| b.pressed());
        assert_eq!(
            events,
            [false, false, false, false, true, false, false, false, false, true]
        );
    }
}
