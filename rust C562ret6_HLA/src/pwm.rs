use crate::{
    io::Reg,
    regs::{rcc, tim1::*},
    Error, Pin, CLOCK_HZ,
};

pub struct Tim1(pub(crate) ());
pub struct Pwm {
    compare: Reg,
    ticks: u32,
    divider: u32,
}

fn setup(hz: u32, channels: u32) -> Result<(u32, u32), Error> {
    // 周期上限取 65535，确保 100% 时比较值也能装进 16 位 CCR。
    if !(1..=CLOCK_HZ / 2).contains(&hz) {
        return Err(Error::InvalidFrequency);
    }
    let divider = CLOCK_HZ.div_ceil(hz).div_ceil(u16::MAX as u32);
    let scale = hz * divider;
    let ticks = (CLOCK_HZ + scale / 2) / scale;
    rcc::APB2ENR.enable(rcc::TIM1EN);
    rcc::APB2RSTR.reset(rcc::TIM1RST);
    PSC.write(divider - 1);
    ARR.write(ticks - 1);
    CCR1.write(0);
    CCR3.write(0);
    CCMR1.write((6 << OC1M_SHIFT) | OC1PE);
    CCMR2.write((6 << OC3M_SHIFT) | OC3PE);
    EGR.write(UG);
    CCER.write(channels);
    BDTR.write(MOE); // 高级定时器还需要打开总输出。
    CR1.write(ARPE | CEN);
    Ok((divider, ticks))
}

impl Tim1 {
    /// PA8 / TIM1_CH1。
    pub fn pwm(self, pin: Pin<0, 8>, hz: u32) -> Result<Pwm, Error> {
        let (divider, ticks) = setup(hz, CC1E)?;
        pin.alternate(1, false);
        Ok(Pwm {
            compare: CCR1,
            divider,
            ticks,
        })
    }
    /// PA5 / TIM1_CH3，NUCLEO 的 LD1 可直接演示呼吸灯。
    pub fn pwm_led(self, pin: Pin<0, 5>, hz: u32) -> Result<Pwm, Error> {
        let (divider, ticks) = setup(hz, CC3E)?;
        pin.alternate(2, false);
        Ok(Pwm {
            compare: CCR3,
            divider,
            ticks,
        })
    }
    /// 同一个定时器，两个引脚共用频率，占空比独立。
    pub fn pwm_pair(self, pa8: Pin<0, 8>, pa5: Pin<0, 5>, hz: u32) -> Result<(Pwm, Pwm), Error> {
        let (divider, ticks) = setup(hz, CC1E | CC3E)?;
        pa8.alternate(1, false);
        pa5.alternate(2, false);
        Ok((
            Pwm {
                compare: CCR1,
                divider,
                ticks,
            },
            Pwm {
                compare: CCR3,
                divider,
                ticks,
            },
        ))
    }
}

impl Pwm {
    pub fn set_percent(&mut self, percent: u8) -> Result<(), Error> {
        if percent > 100 {
            return Err(Error::InvalidDuty);
        }
        self.compare
            .write((self.ticks * u32::from(percent) + 50) / 100);
        Ok(())
    }
    /// 直接给出高电平微秒数，例如 50 Hz 下使用 1500。
    pub fn set_pulse_us(&mut self, us: u32) -> Result<(), Error> {
        let cycles = u64::from(us) * u64::from(CLOCK_HZ / 1_000_000);
        if cycles > u64::from(self.ticks * self.divider) {
            return Err(Error::InvalidDuty);
        }
        self.compare
            .write((cycles as u32 + self.divider / 2) / self.divider);
        Ok(())
    }
    pub fn off(&mut self) {
        self.compare.write(0);
    }
}
impl embedded_hal::pwm::Error for Error {
    fn kind(&self) -> embedded_hal::pwm::ErrorKind {
        embedded_hal::pwm::ErrorKind::Other
    }
}
impl embedded_hal::pwm::ErrorType for Pwm {
    type Error = Error;
}
impl embedded_hal::pwm::SetDutyCycle for Pwm {
    fn max_duty_cycle(&self) -> u16 {
        self.ticks as u16
    }
    fn set_duty_cycle(&mut self, duty: u16) -> Result<(), Error> {
        if u32::from(duty) > self.ticks {
            return Err(Error::InvalidDuty);
        }
        self.compare.write(u32::from(duty));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Board;
    #[test]
    fn standard_pwm_trait_preserves_full_scale() {
        use embedded_hal::pwm::SetDutyCycle;
        let b = Board::new();
        let mut led = b.tim1.pwm_led(b.pa5, 1_000).unwrap();
        led.set_duty_cycle_fully_on().unwrap();
        assert_eq!(CCR3.read(), ARR.read() + 1);
        assert_eq!(led.set_duty_cycle(48_001), Err(Error::InvalidDuty));
    }
    #[test]
    fn exact_endpoints_and_independent_outputs() {
        let b = Board::new();
        let (mut a, mut c) = b.tim1.pwm_pair(b.pa8, b.pa5, 1_000).unwrap();
        assert_eq!(PSC.read(), 0);
        assert_eq!(ARR.read(), 47_999);
        a.set_percent(25).unwrap();
        c.set_percent(100).unwrap();
        assert_eq!((CCR1.read(), CCR3.read()), (12_000, 48_000));
        assert_eq!(a.set_percent(101), Err(Error::InvalidDuty));
        a.off();
        assert_eq!(CCR1.read(), 0);
    }
    #[test]
    fn servo_and_bounds() {
        let b = Board::new();
        let mut p = b.tim1.pwm(b.pa8, 50).unwrap();
        p.set_pulse_us(1500).unwrap();
        assert_eq!(CCR1.read() * (PSC.read() + 1), 72_000);
        assert!(p.set_pulse_us(20_001).is_err());
        for hz in [1, 50, 1000, 20_000, 24_000_000] {
            let (div, ticks) = setup(hz, CC1E).unwrap();
            assert!((2..=65535).contains(&ticks) && div <= 65536);
        }
        assert!(setup(0, CC1E).is_err());
        assert!(setup(u32::MAX, CC1E).is_err());
    }
}
