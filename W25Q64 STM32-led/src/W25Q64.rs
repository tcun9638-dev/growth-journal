//! W25Q64 SPI Flash 驱动。芯片有 8 MiB，断电后数据还在。
//!
//! 接线（3.3 V 版 W25Q64，STM32F103 的 SPI1）
//! - VCC 接 3.3 V，GND 接 GND。
//! - CS 接 PA4，CLK 接 PA5，DO/MISO 接 PA6，DI/MOSI 接 PA7。
//! - 如果引出了 WP# 和 HOLD#，把它们接到 3.3 V。
//!
//! 芯片地址从 0x000000 到 0x7FFFFF。256 字节是一页，4096 字节是一个扇区。
//! 写入只能把位从 1 改成 0。要把 0 变回 1，得擦除整个扇区，擦完每个字节都是 0xFF。

use stm32f1xx_hal::{
    gpio::{Alternate, Input, Output, PA4, PA5, PA6, PA7},
    pac::SPI1,
    prelude::*,
    spi::{Spi, Spi1NoRemap},
};

// 给 HAL 的 SPI1 类型起个短名字。三个引脚按 CLK、MISO、MOSI 的顺序填。
type FlashSpi = Spi<SPI1, Spi1NoRemap, (PA5<Alternate>, PA6<Input>, PA7<Alternate>), u8>;
pub const CAPACITY_BYTES: usize = 8 * 1024 * 1024;
const PAGE_SIZE: usize = 256;

pub struct W25q64 {
    spi: FlashSpi,
    cs: PA4<Output>,
}

impl W25q64 {
    /// 把配好的 SPI 和片选引脚交给驱动。CS 拉低开始一条命令，拉高结束。
    pub fn new(spi: FlashSpi, mut cs: PA4<Output>) -> Self {
        cs.set_high();
        Self { spi, cs }
    }

    /// 读出三个 ID 字节，依次是厂商、芯片类型、容量。
    pub fn read_id(&mut self) -> [u8; 3] {
        // SPI 每发一个字节，也会同时收一个字节。
        // 发完 0x9F 再发三个 0，给芯片继续打时钟，让它有机会把 ID 送回来。
        let mut bytes = [0x9F, 0, 0, 0];
        self.cs.set_low();
        self.spi.transfer(&mut bytes).unwrap();
        self.cs.set_high();
        [bytes[1], bytes[2], bytes[3]]
    }

    /// 从 addr 开始读，out 有几个字节就读几个字节。
    /// 例如 `flash.read(0x1000, &mut buf)` 会把读到的数据放进 buf。
    pub fn read(&mut self, addr: u32, out: &mut [u8]) {
        out.fill(0); // 读取时在 MOSI 上发送 0，收到的字节会直接覆盖 out。
        self.cs.set_low();
        self.send_address(0x03, addr);
        self.spi.transfer(out).unwrap();
        self.cs.set_high();
    }

    /// 从 addr 开始写入已经擦过的区域。跨页时会自动分成几次写。
    pub fn write(&mut self, mut addr: u32, mut data: &[u8]) {
        while !data.is_empty() {
            // 假如从页内偏移 254 的位置开始写，这一页就只剩 2 个字节可写。
            // 剩下的数据留给下一页，否则芯片会绕回本页开头。
            let page_left = PAGE_SIZE - addr as usize % PAGE_SIZE;
            let count = data.len().min(page_left);

            self.write_enable();
            self.cs.set_low();
            self.send_address(0x02, addr);
            self.spi.write(&data[..count]).unwrap();
            self.cs.set_high(); // CS 拉高后，芯片才真正开始写 Flash。
            self.wait_ready();

            addr += count as u32;
            data = &data[count..]; // 拿掉刚写完的一段，接着写剩下的。
        }
    }

    /// 擦除 addr 所在的整个 4 KiB 扇区。
    /// 例如擦除 0x1000，0x1000 到 0x1FFF 都会变成 0xFF。
    pub fn erase_sector(&mut self, addr: u32) {
        self.write_enable();
        self.cs.set_low();
        self.send_address(0x20, addr);
        self.cs.set_high();
        self.wait_ready();
    }

    fn send_address(&mut self, command: u8, addr: u32) {
        // 先发命令，再发地址的三个字节。比如 0x123456 就按 12、34、56 的顺序发。
        let [_, high, middle, low] = addr.to_be_bytes();
        self.spi.write(&[command, high, middle, low]).unwrap();
    }

    fn write_enable(&mut self) {
        // 每写一页或擦一个扇区前，都要单独发一次 0x06，告诉芯片允许这一次操作。
        self.cs.set_low();
        self.spi.write(&[0x06]).unwrap();
        self.cs.set_high();
    }

    fn wait_ready(&mut self) {
        loop {
            // 0x05 读状态。最低位为 1 表示芯片还在忙，为 0 表示写入或擦除结束。
            let mut bytes = [0x05, 0];
            self.cs.set_low();
            self.spi.transfer(&mut bytes).unwrap();
            self.cs.set_high();
            if bytes[1] & 1 == 0 {
                break;
            }
        }
    }
}
