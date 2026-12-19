//! ADC1 单端单次采样，12 位。引脚到通道按 DS14927 的 LQFP64 列映射。
use crate::{
    regs::{adc1::*, rcc},
    time, Error, Pin,
};

pub struct Adc1(pub(crate) ());
pub struct Adc(());
pub struct Analog(u8);

macro_rules! inputs {
    ($($port:literal, $pin:literal => $ch:literal;)*) => { $(
        impl Pin<$port,$pin> {
            pub fn analog(self) -> Analog {
                self.into_analog_input();
                Analog($ch)
            }
        }
    )* };
}
inputs! {
    0,0 => 0; 0,1 => 1; 0,2 => 2; 0,3 => 3; 0,4 => 4; 0,5 => 5; 0,6 => 6; 0,7 => 7;
    2,0 => 8; 2,1 => 9; 2,2 => 10; 2,3 => 11;
}

impl Adc1 {
    /// 使用 HCLK / 4 = 12 MHz。退出深度掉电，稳定内部稳压器后自校准。
    pub fn open(self) -> Result<Adc, Error> {
        rcc::CCIPR2.update(rcc::ADCDACSEL | rcc::ADCDACPRE, 2 << rcc::ADCDACPRE_SHIFT);
        rcc::AHB2ENR.enable(rcc::ADCEN);
        rcc::AHB2RSTR.reset(rcc::ADCRST);
        CR.write(0);
        CR.write(ADVREGEN);
        time::delay_us(20);
        time::wait(5_000, || ISR.read() & LDORDY != 0)?;
        CR.write(ADVREGEN | ADCAL);
        time::wait(250_000, || CR.read() & ADCAL == 0)?;
        time::delay_us(4);
        ISR.write(ADRDY);
        CR.write(ADVREGEN | ADEN);
        time::wait(5_000, || ISR.read() & ADRDY != 0)?;
        Ok(Adc(()))
    }
}
impl Adc {
    pub fn read(&mut self, pin: &mut Analog) -> Result<u16, Error> {
        time::wait(5_000, || CR.read() & ADSTART == 0)?;
        let channel = u32::from(pin.0);
        let smpr = if channel < 10 { SMPR1 } else { SMPR2 };
        let shift = (channel % 10) * 3;
        smpr.update(7 << shift, 6 << shift); // 139 个采样周期
        PCSEL.write(1 << channel);
        SQR1.write(channel << SQ1_SHIFT);
        ISR.write(EOC | EOS | OVR);
        CR.write(ADVREGEN | ADSTART); // ADEN 为写 1 置位，已使能时不再置位。
        time::wait(5_000, || ISR.read() & (EOC | OVR) != 0)?;
        if ISR.read() & OVR != 0 {
            return Err(Error::Overrun);
        }
        Ok((DR.read() & 0xfff) as u16)
    }
    /// vref_mv 填板上 VREF+ 的实际毫伏值。
    pub fn read_mv(&mut self, pin: &mut Analog, vref_mv: u16) -> Result<u16, Error> {
        Ok(to_mv(self.read(pin)?, vref_mv))
    }
}

fn to_mv(sample: u16, vref_mv: u16) -> u16 {
    ((u32::from(sample) * u32::from(vref_mv) + 2047) / 4095) as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{io::mock, Board};
    #[test]
    fn adc_channel_and_scale() {
        mock::clear();
        let b = Board::new();
        let mut pin = b.pc2.analog();
        ISR.feed(&[LDORDY, ADRDY, EOC, EOC]);
        CR.feed(&[ADCAL, 0, ADEN]);
        DR.feed(&[2048]);
        let mut adc = b.adc1.open().unwrap();
        assert_eq!(adc.read_mv(&mut pin, 3300), Ok(1650));
        assert_eq!(PCSEL.read(), 1 << 10);
        assert_eq!(SQR1.read(), 10 << 6);
        assert_eq!(to_mv(0, 3300), 0);
        assert_eq!(to_mv(4095, 3300), 3300);
    }
    #[test]
    fn missing_regulator_returns_error() {
        mock::clear();
        assert!(matches!(Board::new().adc1.open(), Err(Error::Timeout)));
    }
}
