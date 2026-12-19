//! I2C1 硬件主机，标准模式，7 位未左移地址。上拉由外部电阻提供。
use crate::{
    regs::{i2c1::*, rcc},
    time, Error, Pin,
};
use embedded_hal::i2c::{self, Operation};

pub struct I2c(());
const ERRORS: u32 = BERR | ARLO | OVR | NACKF;

pub fn i2c1(scl: Pin<1, 6>, sda: Pin<1, 7>) -> I2c {
    rcc::CCIPR2.update(rcc::I2C1SEL, 0);
    rcc::APB1LENR.enable(rcc::I2C1EN);
    scl.alternate(4, true);
    sda.alternate(4, true);
    configure();
    I2c(())
}
fn configure() {
    rcc::APB1LRSTR.reset(rcc::I2C1RST);
    // 48 MHz / 4，每拍 83.33 ns。低 63 拍、高 57 拍，另加同步和线路延迟。
    TIMINGR.write((3 << 28) | (15 << 20) | (4 << 16) | (56 << 8) | 62);
    CR1.write(PE);
}
fn wait_for(flag: u32) -> Result<(), Error> {
    let start = time::now();
    loop {
        let status = ISR.read();
        if status & ARLO != 0 {
            return Err(Error::ArbitrationLost);
        }
        if status & BERR != 0 {
            return Err(Error::Bus);
        }
        if status & OVR != 0 {
            return Err(Error::Overrun);
        }
        if status & NACKF != 0 {
            return Err(Error::Nack);
        }
        if status & flag != 0 {
            return Ok(());
        }
        if status & STOPF != 0 {
            return Err(Error::Bus);
        }
        if time::now().wrapping_sub(start) >= 25_000 {
            return Err(Error::Timeout);
        }
    }
}
impl I2c {
    pub fn write(&mut self, addr: u8, data: &[u8]) -> Result<(), Error> {
        i2c::I2c::write(self, addr, data)
    }
    pub fn read(&mut self, addr: u8, data: &mut [u8]) -> Result<(), Error> {
        i2c::I2c::read(self, addr, data)
    }
    pub fn write_read(&mut self, addr: u8, tx: &[u8], rx: &mut [u8]) -> Result<(), Error> {
        i2c::I2c::write_read(self, addr, tx, rx)
    }

    fn transfer(addr: u8, ops: &mut [Operation<'_>]) -> Result<(), Error> {
        time::wait(25_000, || ISR.read() & BUSY == 0)?;
        ICR.write(ERRORS | STOPF);
        let mut start = true;
        for i in 0..ops.len() {
            let read = matches!(ops[i], Operation::Read(_));
            let last = i + 1 == ops.len();
            let same_next = !last && read == matches!(ops[i + 1], Operation::Read(_));
            let len = length(&ops[i]);
            let mut pos = 0;
            while pos < len {
                let n = (len - pos).min(255);
                let reload = pos + n < len || same_next;
                let mut control = (u32::from(addr) << 1) | ((n as u32) << NBYTES_SHIFT);
                if read {
                    control |= RD_WRN;
                }
                if start {
                    control |= START;
                }
                if reload {
                    control |= RELOAD;
                } else if last {
                    control |= AUTOEND;
                }
                CR2.write(control);
                match &mut ops[i] {
                    Operation::Write(bytes) => {
                        for &v in &bytes[pos..pos + n] {
                            wait_for(TXIS)?;
                            TXDR.write(v.into());
                        }
                    }
                    Operation::Read(bytes) => {
                        for v in &mut bytes[pos..pos + n] {
                            wait_for(RXNE)?;
                            *v = RXDR.read() as u8;
                        }
                    }
                }
                // 同方向续传用 RELOAD，换方向先等 TC 再发重复起始，最后硬件发 STOP。
                wait_for(if reload {
                    TCR
                } else if last {
                    STOPF
                } else {
                    TC
                })?;
                start = !reload;
                pos += n;
            }
        }
        ICR.write(STOPF);
        Ok(())
    }
}
fn length(op: &Operation<'_>) -> usize {
    match op {
        Operation::Read(b) => b.len(),
        Operation::Write(b) => b.len(),
    }
}
impl i2c::Error for Error {
    fn kind(&self) -> i2c::ErrorKind {
        use i2c::ErrorKind::*;
        match self {
            Error::Nack => NoAcknowledge(i2c::NoAcknowledgeSource::Unknown),
            Error::ArbitrationLost => ArbitrationLoss,
            Error::Bus => Bus,
            Error::Overrun => Overrun,
            _ => Other,
        }
    }
}
impl i2c::ErrorType for I2c {
    type Error = Error;
}
impl i2c::I2c for I2c {
    fn transaction(&mut self, addr: u8, ops: &mut [Operation<'_>]) -> Result<(), Error> {
        if !(0x08..=0x77).contains(&addr) {
            return Err(Error::InvalidAddress);
        }
        if ops.is_empty() {
            return Ok(());
        }
        if ops.iter().any(|op| length(op) == 0) {
            return Err(Error::EmptyTransfer);
        }
        let result = Self::transfer(addr, ops);
        if let Err(err) = result {
            if err == Error::Nack {
                let _ = time::wait(1_000, || ISR.read() & STOPF != 0);
            }
            // 清除本机标志及 FIFO。外部设备持续拉低总线时仍会超时。
            configure();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::mock;
    #[test]
    fn repeated_start_and_address() {
        mock::clear();
        let mut bus = I2c(());
        let mut buf = [0; 2];
        ISR.feed(&[0, TXIS, TC, RXNE, RXNE, STOPF]);
        RXDR.feed(&[3, 7]);
        bus.write_read(0x3c, &[0x11], &mut buf).unwrap();
        assert_eq!(buf, [3, 7]);
        assert_eq!(
            CR2.writes(),
            [
                0x78 | START | 1 << 16,
                0x78 | START | RD_WRN | 2 << 16 | AUTOEND
            ]
        );
    }
    #[test]
    fn invalid_nack_busy_and_retry() {
        mock::clear();
        let mut bus = I2c(());
        assert_eq!(bus.write(0x78, &[0]), Err(Error::InvalidAddress));
        assert_eq!(bus.write(0x3c, &[]), Err(Error::EmptyTransfer));
        assert!(CR2.writes().is_empty());
        ISR.feed(&[0, NACKF, STOPF]);
        assert_eq!(bus.write(0x3c, &[1]), Err(Error::Nack));
        ISR.write(BUSY);
        assert_eq!(bus.write(0x3c, &[1]), Err(Error::Timeout));
        ISR.feed(&[0, TXIS, STOPF]);
        assert_eq!(bus.write(0x3c, &[2]), Ok(()));
    }
    #[test]
    fn long_write_continues_without_second_start() {
        mock::clear();
        let mut status = [TXIS; 259];
        status[0] = 0;
        status[256] = TCR;
        status[258] = STOPF;
        ISR.feed(&status);
        I2c(()).write(0x3c, &[42; 256]).unwrap();
        assert_eq!(TXDR.writes().len(), 256);
        assert_eq!(
            CR2.writes(),
            [0x78 | START | 255 << 16 | RELOAD, 0x78 | 1 << 16 | AUTOEND]
        );
    }
}
