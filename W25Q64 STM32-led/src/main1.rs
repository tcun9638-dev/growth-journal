//! 上电后扫描 W25Q64 或 EN25Q64，在 OLED 上显示容量和占用。

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;
use stm32f1xx_hal::{
    gpio::PinState,
    pac,
    prelude::*,
    spi::{Mode, Phase, Polarity, Spi, Spi1NoRemap},
};

mod oled;
#[path = "W25Q64.rs"]
mod w25q64;

use oled::Oled;
use w25q64::{W25q64, CAPACITY_BYTES};

const MIB: usize = 1024 * 1024;
const CAPACITY_MIB: u32 = (CAPACITY_BYTES / MIB) as u32;

// 想练习擦除和写入时，把它改成 true。地址 0 开始的 4 KiB 会被擦掉。
const WRITE_DEMO: bool = false;

#[entry]
fn main() -> ! {
    let dp = pac::Peripherals::take().unwrap();
    let mut flash = dp.FLASH.constrain();
    let clocks = dp
        .RCC
        .constrain()
        .cfgr
        .use_hse(8.MHz())
        .sysclk(72.MHz())
        .pclk1(36.MHz())
        .freeze(&mut flash.acr);
    let mut afio = dp.AFIO.constrain();
    let mut gpioa = dp.GPIOA.split();
    let mut gpiob = dp.GPIOB.split();

    let cs = gpioa
        .pa4
        .into_push_pull_output_with_state(&mut gpioa.crl, PinState::High);
    let sck = gpioa.pa5.into_alternate_push_pull(&mut gpioa.crl);
    let miso = gpioa.pa6.into_floating_input(&mut gpioa.crl);
    let mosi = gpioa.pa7.into_alternate_push_pull(&mut gpioa.crl);
    let mode = Mode {
        polarity: Polarity::IdleLow,
        phase: Phase::CaptureOnFirstTransition,
    }; // SPI 模式 0，时钟平时为低，升高时读取数据。
    let spi = Spi::<_, Spi1NoRemap, _, _>::spi1(
        dp.SPI1,
        (sck, miso, mosi),
        &mut afio.mapr,
        mode,
        4_500.kHz(),
        clocks,
    );
    let mut storage = W25q64::new(spi, cs);

    let scl = gpiob.pb8.into_open_drain_output(&mut gpiob.crh);
    let sda = gpiob.pb9.into_open_drain_output(&mut gpiob.crh);
    let mut oled = Oled::new(scl, sda);

    let [maker, model, capacity] = storage.read_id();
    // 0xEF 是华邦的厂商编号，0x17 对应 8 MiB。不同版本的芯片类型字节可能不同。
    let winbond = maker == 0xEF && capacity == 0x17;
    let en25q64 = [maker, model, capacity] == [0x1C, 0x30, 0x17];
    if winbond || en25q64 {
        // EN25Q64 仅启用读取，擦写演示仍限定在原来的华邦芯片上。
        if WRITE_DEMO && winbond {
            storage.erase_sector(0);
            storage.write(0, b"RUST");
        }
        let name = if en25q64 { "EN25Q64" } else { "W25Q64" };
        show_usage(&mut oled, &mut storage, name);
        oled.show_string(72, 0, name, 1);
    } else {
        oled.show_string(0, 16, "Unknown Flash ID", 1);
    }

    oled.show_string(0, 0, "ID:", 1);
    oled.show_hex(24, 0, u32::from_be_bytes([0, maker, model, capacity]), 6, 1);
    oled.refresh();

    loop {
        cortex_m::asm::wfi();
    }
}

fn show_usage(oled: &mut Oled, storage: &mut W25q64, name: &str) {
    oled.show_string(0, 0, "Scanning", 1);
    oled.show_string(54, 0, name, 1);
    oled.show_char(6, 16, '/', 1);
    oled.show_num(12, 16, CAPACITY_MIB, 1, 1);
    oled.show_string(24, 16, "MiB", 1);

    // 每次只借 1 KiB 的内存来读。读完这一段，下一段继续用同一个数组。
    let mut block = [0; 1024];
    let mut used = 0_u32;
    for addr in (0..CAPACITY_BYTES).step_by(block.len()) {
        if addr % MIB == 0 {
            oled.show_num(0, 16, (addr / MIB) as u32, 1, 1);
            oled.refresh();
        }
        storage.read(addr as u32, &mut block);
        for &byte in &block {
            // Flash 擦完是 0xFF。这里把读到的其他值都算作已用。
            if byte != 0xFF {
                used += 1;
            }
        }
    }

    oled.clear();
    oled.show_string(0, 12, "Total:", 1);
    oled.show_num(42, 12, CAPACITY_MIB, 1, 1);
    oled.show_string(54, 12, "MiB", 1);

    oled.show_string(0, 24, "Used:", 1);
    // 算出要显示几位数字，0 也占一位。
    let digits = (used.max(1).ilog10() + 1) as usize;
    oled.show_num(36, 24, used, digits, 1);
    oled.show_char(42 + digits * 6, 24, 'B', 1);

    // 先乘 10000 再除，整数就能保留两位小数。比如 1250 显示成 12.50%。
    let hundredths = (u64::from(used) * 10_000 / CAPACITY_BYTES as u64) as u32;
    if used > 0 && hundredths == 0 {
        oled.show_string(0, 36, "<0.01%", 2);
    } else {
        let whole = hundredths / 100;
        let digits = (whole.max(1).ilog10() + 1) as usize;
        let dot_x = digits * 12;
        oled.show_num(0, 36, whole, digits, 2);
        oled.show_char(dot_x, 36, '.', 2);
        oled.show_num(dot_x + 12, 36, hundredths % 100, 2, 2);
        oled.show_char(dot_x + 36, 36, '%', 2);
    }

    let mut first_bytes = [0; 4];
    storage.read(0, &mut first_bytes);
    oled.show_string(0, 56, "000000:", 1);
    oled.show_hex(48, 56, u32::from_be_bytes(first_bytes), 8, 1);
}
