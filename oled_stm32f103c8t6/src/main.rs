//! 新项目模板：板载 PC13 小灯每 0.5 秒闪一次。
//! 在这个文件里写你自己的程序。烧录：终端里执行 `cargo run --release`，或按 F5 调试。

#![no_std] // 单片机没有操作系统，不用标准库 std
#![no_main] // 不用普通的 main 入口，入口由下面的 #[entry] 指定

use cortex_m_rt::entry;
use panic_halt as _; // 出错时原地停住
use stm32f1xx_hal::{pac, prelude::*};

#[entry]
fn main() -> ! {
    // 拿到外设：cp = 内核外设（SysTick 等），dp = 芯片外设（GPIO、定时器等）
    let cp = cortex_m::Peripherals::take().unwrap();
    let dp = pac::Peripherals::take().unwrap();

    // 时钟：外部 8MHz 晶振，倍频到 72MHz
    let mut flash = dp.FLASH.constrain();
    let rcc = dp.RCC.constrain();
    let clocks = rcc
        .cfgr
        .use_hse(8.MHz())
        .sysclk(72.MHz())
        .freeze(&mut flash.acr);

    // PC13 设成推挽输出（板载小灯，低电平亮）
    let mut gpioc = dp.GPIOC.split();
    let mut led = gpioc.pc13.into_push_pull_output(&mut gpioc.crh);

    // 用 SysTick 做延时
    let mut delay = cp.SYST.delay(&clocks);

    loop {
        led.toggle(); // 亮 ↔ 灭 翻转
        delay.delay_ms(500_u32);
    }
}
