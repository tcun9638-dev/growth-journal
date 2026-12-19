use crate::{
    regs::{rcc, usart2::*},
    time, Error, Pin, CLOCK_HZ,
};
use core::fmt;

pub struct Uart(());

fn divider(baud: u32) -> Result<u32, Error> {
    if !(1..=CLOCK_HZ / 16).contains(&baud) {
        return Err(Error::InvalidBaud);
    }
    let div = (CLOCK_HZ + baud / 2) / baud;
    // 16 倍过采样，误差超过 2% 时不静默使用错误的波特率。
    if div > 65535 || (baud * div).abs_diff(CLOCK_HZ) > CLOCK_HZ / 50 {
        return Err(Error::InvalidBaud);
    }
    Ok(div)
}

/// USART2，TX=PA2，RX=PA3，8 数据位、无校验、1 停止位。
pub fn uart2(tx: Pin<0, 2>, rx: Pin<0, 3>, baud: u32) -> Result<Uart, Error> {
    let brr = divider(baud)?;
    rcc::CCIPR1.update(rcc::USART2SEL, 0);
    rcc::APB1LENR.enable(rcc::USART2EN);
    rcc::APB1LRSTR.reset(rcc::USART2RST);
    tx.alternate(7, false);
    rx.alternate(7, false);
    BRR.write(brr);
    CR1.write(UE | TE | RE);
    time::wait(50_000, || ISR.read() & (TEACK | REACK) == (TEACK | REACK))?;
    Ok(Uart(()))
}

impl Uart {
    /// 阻塞写入，含最后一位发出。每个等待点最多 50 ms。
    pub fn write(&mut self, bytes: &[u8]) -> Result<(), Error> {
        if bytes.is_empty() {
            return Ok(());
        }
        for &byte in bytes {
            time::wait(50_000, || ISR.read() & TXFNF != 0)?;
            TDR.write(byte.into());
        }
        time::wait(50_000, || ISR.read() & TC != 0)
    }
    pub fn print(&mut self, s: &str) -> Result<(), Error> {
        self.write(s.as_bytes())
    }
    /// 没收到数据时立即返回 Ok(None)。错误字节会被丢弃。
    pub fn try_read(&mut self) -> Result<Option<u8>, Error> {
        let status = ISR.read();
        let errors = status & (PE | FE | NE | ORE);
        if errors != 0 {
            if status & RXFNE != 0 {
                let _ = RDR.read();
            }
            ICR.write(errors);
            return Err(if errors & ORE != 0 {
                Error::Overrun
            } else {
                Error::Serial
            });
        }
        Ok((status & RXFNE != 0).then(|| RDR.read() as u8))
    }
    pub fn read_byte(&mut self, timeout_ms: u16) -> Result<u8, Error> {
        let start = time::now();
        loop {
            if let Some(byte) = self.try_read()? {
                return Ok(byte);
            }
            if time::now().wrapping_sub(start) >= u32::from(timeout_ms) * 1000 {
                return Err(Error::Timeout);
            }
        }
    }
}
impl fmt::Write for Uart {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.print(s).map_err(|_| fmt::Error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{io::mock, Board};
    #[test]
    fn baud_and_send() {
        mock::clear();
        for baud in [0, 100, 3_000_001, u32::MAX] {
            assert!(divider(baud).is_err());
        }
        assert_eq!(divider(9600), Ok(5000));
        let b = Board::new();
        ISR.feed(&[TEACK | REACK, TXFNF, TXFNF, TC]);
        let mut u = uart2(b.pa2, b.pa3, 115200).unwrap();
        assert_eq!(BRR.read(), 417);
        u.print("Hi").unwrap();
        assert_eq!(TDR.writes(), [72, 105]);
        assert_eq!(u.print("x"), Err(Error::Timeout));
    }
    #[test]
    fn uart_errors_and_recovery() {
        mock::clear();
        ISR.feed(&[0, ORE | RXFNE, RXFNE]);
        RDR.feed(&[13, 42]);
        let mut u = Uart(());
        assert_eq!(u.try_read(), Ok(None));
        assert_eq!(u.try_read(), Err(Error::Overrun));
        assert_eq!(ICR.read(), ORE);
        assert_eq!(u.read_byte(20), Ok(42));
        assert_eq!(u.read_byte(1), Err(Error::Timeout));
    }
}
