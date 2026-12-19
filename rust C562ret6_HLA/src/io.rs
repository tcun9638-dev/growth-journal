//! 唯一直接访问硬件的模块。地址来自私有的 regs，应用不能创建 Reg。
#[derive(Clone, Copy)]
pub(crate) struct Reg(pub(crate) usize);

#[cfg(not(test))]
impl Reg {
    #[inline]
    pub fn read(self) -> u32 {
        // SAFETY: SVD 生成的 32 位对齐外设地址，调用方先开时钟。
        unsafe { core::ptr::read_volatile(self.0 as *const u32) }
    }
    #[inline]
    pub fn write(self, value: u32) {
        // SAFETY: 与 read 相同。引脚和外设令牌由 init 唯一发放。
        unsafe { core::ptr::write_volatile(self.0 as *mut u32, value) }
    }
    // SPI 只传一帧时必须用 8 位访问，以免硬件将 32 位写操作拆成四个字节。
    #[inline]
    pub fn read_byte(self) -> u8 {
        // SAFETY: 仅用于支持字节读取的 SPI RXDR。
        unsafe { core::ptr::read_volatile(self.0 as *const u8) }
    }
    #[inline]
    pub fn write_byte(self, value: u8) {
        // SAFETY: 仅用于支持字节写入的 SPI TXDR。
        unsafe { core::ptr::write_volatile(self.0 as *mut u8, value) }
    }
}

impl Reg {
    pub fn update(self, clear: u32, set: u32) {
        // 不同引脚会共用一个配置寄存器，读改写期间避免中断插入。
        #[cfg(all(not(test), target_arch = "arm"))]
        cortex_m::interrupt::free(|_| self.write((self.read() & !clear) | set));
        #[cfg(test)]
        self.write((self.read() & !clear) | set);
    }

    pub fn enable(self, mask: u32) {
        self.update(0, mask);
        let _ = self.read(); // RCC 开钟后回读，等待外设总线生效。
    }
    pub fn reset(self, mask: u32) {
        self.update(0, mask);
        self.update(mask, 0);
    }
}

#[cfg(test)]
pub mod mock {
    use super::Reg;
    use std::{
        cell::RefCell,
        collections::{HashMap, VecDeque},
        vec::Vec,
    };
    #[derive(Default)]
    struct Bank {
        values: HashMap<usize, u32>,
        reads: HashMap<usize, VecDeque<u32>>,
        writes: Vec<(usize, u32)>,
    }
    std::thread_local! { static BANK: RefCell<Bank> = RefCell::new(Bank::default()); }
    pub fn clear() {
        BANK.with_borrow_mut(|b| *b = Bank::default());
    }
    impl Reg {
        pub fn feed(self, values: &[u32]) {
            BANK.with_borrow_mut(|b| {
                b.reads.insert(self.0, values.iter().copied().collect());
            });
        }
        pub fn writes(self) -> Vec<u32> {
            BANK.with_borrow(|b| {
                b.writes
                    .iter()
                    .filter(|w| w.0 == self.0)
                    .map(|w| w.1)
                    .collect()
            })
        }
        pub fn read(self) -> u32 {
            BANK.with_borrow_mut(|b| {
                if let Some(v) = b.reads.get_mut(&self.0).and_then(VecDeque::pop_front) {
                    return v;
                }
                let value = b.values.entry(self.0).or_default();
                if self.0 == crate::regs::tim2::CNT.0 {
                    *value = value.wrapping_add(100);
                }
                *value
            })
        }
        pub fn write(self, value: u32) {
            BANK.with_borrow_mut(|b| {
                b.values.insert(self.0, value);
                b.writes.push((self.0, value));
            });
        }
        pub fn write_byte(self, value: u8) {
            self.write(value.into());
        }
        pub fn read_byte(self) -> u8 {
            self.read() as u8
        }
    }
}
