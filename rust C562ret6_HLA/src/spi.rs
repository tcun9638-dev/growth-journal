//! SPI1 全双工主机，8 位 MSB 先发，软件控制片选。
use crate::{
    regs::{rcc, spi1::*},
    time, Error, Output, Pin, CLOCK_HZ,
};
use embedded_hal::spi::{self, Phase, Polarity, SpiBus};
pub use embedded_hal::spi::{Mode, MODE_0, MODE_1, MODE_2, MODE_3};

pub struct Spi {
    prescaler: u32,
    mode: Mode,
}

/// 选择不超过 max_hz 的最快硬件分频。PA5 此时用作时钟，不能再作 LED。
pub fn spi1(
    sck: Pin<0, 5>,
    miso: Pin<0, 6>,
    mosi: Pin<0, 7>,
    max_hz: u32,
    mode: Mode,
) -> Result<Spi, Error> {
    let prescaler = (0..=7)
        .find(|p| CLOCK_HZ >> (p + 1) <= max_hz)
        .ok_or(Error::InvalidFrequency)?;
    rcc::CCIPR1.update(rcc::SPI1SEL, 0);
    rcc::APB2ENR.enable(rcc::SPI1EN);
    let spi = Spi { prescaler, mode };
    spi.configure();
    sck.alternate(5, false);
    miso.alternate(5, false);
    mosi.alternate(5, false);
    Ok(spi)
}

impl Spi {
    fn configure(&self) {
        rcc::APB2RSTR.reset(rcc::SPI1RST);
        let mut config = MASTER | SSM | AFCNTR;
        if self.mode.polarity == Polarity::IdleHigh {
            config |= CPOL;
        }
        if self.mode.phase == Phase::CaptureOnSecondTransition {
            config |= CPHA;
        }
        CFG1.write(7 | (7 << 16) | self.prescaler << MBR_SHIFT);
        CFG2.write(config);
        CR1.write(SSI);
    }
    pub fn hz(&self) -> u32 {
        CLOCK_HZ >> (self.prescaler + 1)
    }
    pub fn write(&mut self, data: &[u8]) -> Result<(), Error> {
        SpiBus::write(self, data)
    }
    pub fn transfer_in_place(&mut self, data: &mut [u8]) -> Result<(), Error> {
        SpiBus::transfer_in_place(self, data)
    }
    /// 低有效片选。闭包返回错误也会释放 CS。
    pub fn with_cs<T>(
        &mut self,
        cs: &mut Output,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        cs.low();
        let result = f(self);
        cs.high();
        result
    }
    fn wait_for(flag: u32) -> Result<(), Error> {
        let start = time::now();
        loop {
            let s = SR.read();
            if s & OVR != 0 {
                return Err(Error::Overrun);
            }
            if s & (MODF | UDR) != 0 {
                return Err(Error::Bus);
            }
            if s & flag != 0 {
                return Ok(());
            }
            if time::now().wrapping_sub(start) >= 5_000 {
                return Err(Error::Timeout);
            }
        }
    }
    fn byte(tx: u8) -> Result<u8, Error> {
        Self::wait_for(TXP)?;
        TXDR.write_byte(tx);
        Self::wait_for(RXP)?;
        Ok(RXDR.read_byte())
    }
    fn run(
        &mut self,
        len: usize,
        mut exchange: impl FnMut(usize) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let mut pos = 0;
        while pos < len {
            let n = (len - pos).min(65535);
            CR2.write(n as u32);
            CR1.write(SSI | SPE);
            CR1.write(SSI | SPE | CSTART);
            let result = (pos..pos + n)
                .try_for_each(&mut exchange)
                .and_then(|_| Self::wait_for(EOT));
            if let Err(error) = result {
                self.configure(); // 超时或总线错误后复位 SPI1，清理残留帧。
                return Err(error);
            }
            IFCR.write(EOTC | TXTFC);
            CR1.write(SSI);
            pos += n;
        }
        Ok(())
    }
}
impl spi::Error for Error {
    fn kind(&self) -> spi::ErrorKind {
        match self {
            Error::Overrun => spi::ErrorKind::Overrun,
            _ => spi::ErrorKind::Other,
        }
    }
}
impl spi::ErrorType for Spi {
    type Error = Error;
}
impl SpiBus for Spi {
    fn read(&mut self, data: &mut [u8]) -> Result<(), Error> {
        self.transfer(data, &[])
    }
    fn write(&mut self, data: &[u8]) -> Result<(), Error> {
        self.transfer(&mut [], data)
    }
    fn transfer(&mut self, rx: &mut [u8], tx: &[u8]) -> Result<(), Error> {
        self.run(rx.len().max(tx.len()), |i| {
            let value = Self::byte(tx.get(i).copied().unwrap_or(0))?;
            if let Some(dest) = rx.get_mut(i) {
                *dest = value;
            }
            Ok(())
        })
    }
    fn transfer_in_place(&mut self, data: &mut [u8]) -> Result<(), Error> {
        self.run(data.len(), |i| {
            data[i] = Self::byte(data[i])?;
            Ok(())
        })
    }
    fn flush(&mut self) -> Result<(), Error> {
        Ok(())
    } // run 已等待 EOT
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{io::mock, regs::gpio, Board, Level};
    #[test]
    fn bytes_clock_and_chip_select_on_error() {
        mock::clear();
        let b = Board::new();
        let mut cs = b.pa4.output(Level::High);
        let mut spi = spi1(b.pa5, b.pa6, b.pa7, 2_000_000, MODE_3).unwrap();
        assert_eq!(spi.hz(), 1_500_000);
        assert_eq!(CFG2.read() & (CPOL | CPHA), CPOL | CPHA);
        let mut data = [0x9f, 0];
        SR.feed(&[TXP, RXP, TXP, RXP, EOT]);
        RXDR.feed(&[0, 0x1c]);
        spi.transfer_in_place(&mut data).unwrap();
        assert_eq!(TXDR.writes(), [0x9f, 0]);
        assert_eq!(data, [0, 0x1c]);
        assert_eq!(spi.with_cs(&mut cs, |s| s.write(&[0])), Err(Error::Timeout));
        assert_eq!(gpio::BSRR[0].writes(), [16, 16 << 16, 16]);
    }
}
