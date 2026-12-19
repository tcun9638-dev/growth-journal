use crate::{
    regs::{rcc, tim2::*},
    Error, CLOCK_HZ,
};

pub(crate) fn start() -> Result<(), Error> {
    rcc::APB1LENR.enable(rcc::TIM2EN);
    rcc::APB1LRSTR.reset(rcc::TIM2RST);
    PSC.write(CLOCK_HZ / 1_000_000 - 1);
    ARR.write(u32::MAX);
    EGR.write(UG); // 立即载入分频值
    SR.write(0);
    CR1.write(CEN);
    let first = now();
    for _ in 0..2048 {
        if now() != first {
            return Ok(());
        }
    }
    Err(Error::Clock)
}

#[inline]
pub(crate) fn now() -> u32 {
    CNT.read()
}

pub(crate) fn wait(timeout_us: u32, mut ready: impl FnMut() -> bool) -> Result<(), Error> {
    let start = now();
    while !ready() {
        if now().wrapping_sub(start) >= timeout_us {
            return Err(Error::Timeout);
        }
    }
    Ok(())
}

pub(crate) fn delay_us(mut us: u32) {
    while us != 0 {
        let block = us.min(1_000_000);
        let start = now();
        // 起始读数可能恰好赶在跳变之前，补足首个不完整的微秒。
        while now().wrapping_sub(start) <= block {
            core::hint::spin_loop();
        }
        us -= block;
    }
}

pub struct Time(pub(crate) ());
impl Time {
    /// 约 71.58 分钟回绕一次，两次读数请用 wrapping_sub 相减。
    pub fn micros(&self) -> u32 {
        now()
    }
    pub fn delay_us(&self, us: u32) {
        delay_us(us);
    }
    pub fn delay_ms(&self, mut ms: u32) {
        while ms > 0 {
            let part = ms.min(1000);
            delay_us(part * 1000);
            ms -= part;
        }
    }
    /// 非阻塞周期，1 至 2_147_483 毫秒。错过多次时只报告一次。
    pub fn every_ms(&self, ms: u32) -> Result<Periodic, Error> {
        if !(1..=2_147_483).contains(&ms) {
            return Err(Error::InvalidFrequency);
        }
        Ok(Periodic {
            last: now(),
            period: ms * 1000,
        })
    }
}
impl embedded_hal::delay::DelayNs for Time {
    fn delay_ns(&mut self, ns: u32) {
        delay_us(ns.div_ceil(1000));
    }
    fn delay_us(&mut self, us: u32) {
        delay_us(us);
    }
    fn delay_ms(&mut self, ms: u32) {
        Time::delay_ms(self, ms);
    }
}

pub struct Periodic {
    last: u32,
    period: u32,
}
impl Periodic {
    pub fn ready(&mut self) -> bool {
        let elapsed = now().wrapping_sub(self.last);
        if elapsed < self.period {
            return false;
        }
        self.last = self.last.wrapping_add(elapsed / self.period * self.period);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn period_survives_wrap_and_skips_missed_events() {
        CNT.feed(&[u32::MAX - 499, 499, 500, 3_700, 3_701, 4_500]);
        let mut p = Time(()).every_ms(1).unwrap();
        assert!(!p.ready());
        assert!(p.ready());
        assert!(p.ready());
        assert!(!p.ready());
        assert!(p.ready());
        assert!(Time(()).every_ms(0).is_err());
    }
    #[test]
    fn timeouts_are_bounded() {
        assert_eq!(wait(500, || false), Err(Error::Timeout));
    }

    #[test]
    fn short_delay_does_not_return_at_first_tick() {
        CNT.feed(&[u32::MAX, 0, 1, 2]);
        delay_us(1);
        assert_eq!(now(), 2);
    }
}
