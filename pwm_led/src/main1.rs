//! 练习：自己动手写 PWM 呼吸灯
//!
//! 这是一个独立的程序（在 Cargo.toml 里用 [[bin]] 登记为 "main1"），
//! 和 main.rs 互不影响。main.rs 是完整的参考答案。
//!
//! 编译：cargo build --release --bin main1
//! 烧录：cargo run   --release --bin main1
//!
//! 规则：
//!   · 每一步写在对应的“✏️ 在这里写”下面。
//!   · 每写完一步就 `cargo build --release --bin main1` 一次，能编译通过再写下一步。
//!     出现 “warning: unused variable” 之类的黄色警告是正常的（变量还没用上），
//!     只有红色的 error 才需要处理。
//!   · Rust 编译器的报错写得很详细，通常会直接告诉你“缺了什么、该怎么改”，先认真读报错。
//!   · 实在卡住了，再去看 main.rs 里同一步的写法。

// ───── 文件开头的固定部分（已写好） ─────
// 为什么 main.rs 里写过了这里还要再写一遍？
//   因为 main1 是另一个独立的程序，它不会读取 main.rs 里的任何东西，
//   所以 no_std、use、常量、函数都要在这个文件里各自声明一遍。

//#![no_std]
//#![no_main]

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;
use stm32f1xx_hal::{
        pac, prelude::*, timer::{Channel, Tim2NoRemap},
};

/// 从最暗到最亮分成多少级
const STEPS: u32 = 200;
/// 每一级停留多少毫秒
const STEP_MS: u32 = 2;

/// 把“第 i 级”换算成占空比（平方曲线，让亮度变化看起来更均匀）
fn gamma(i: u32, max: u32) -> u16 {
    (max * i / STEPS) as u16
}

// ───── 从这里开始自己写 ─────

// #[entry] 标记程序入口。函数名不一定要叫 main，叫 main1 也可以。
#[entry]
fn main1() -> ! {
    // ── 第 1 步：取得外设 ─────────────────────────────────────
    // 要做：声明两个变量
    //   cp：内核外设，用 cortex_m::Peripherals::take()
    //   dp：芯片外设，用 pac::Peripherals::take()
    // 提示：take() 返回的是 Option，要在后面加 .unwrap() 才能把外设取出来。
    // 思考：为什么 take() 不直接返回外设，而要包一层 Option？
    // ✏️ 在这里写：
    let cp = cortex_m::Peripherals::take().unwrap();
    let dp=pac::Peripherals::take().unwrap();
    // ── 第 2 步：配置时钟为 72 MHz ─────────────────────────────
    // 要做：
    //   ① 用 dp.FLASH.constrain() 得到 flash（后面要修改它，所以用 let mut）
    //   ② 用 dp.RCC.constrain() 得到 rcc
    //   ③ 从 rcc.cfgr 开始链式调用：
    //        .use_hse(8.MHz())   使用外部 8 MHz 晶振
    //        .sysclk(72.MHz())   CPU 72 MHz
    //        .pclk1(36.MHz())    APB1 总线 36 MHz
    //        .freeze(&mut flash.acr)   写入硬件
    //      结果存进 clocks。
    // 小实验：故意把 flash 的 mut 去掉再编译，读一读编译器怎么说，然后改回来。
    // ✏️ 在这里写：
    let mut flash = dp.FLASH.constrain();
    let  rcc =dp.RCC.constrain();
    
    let clocks=rcc 
    .cfgr 
    .use_hse(8.MHz())
    .sysclk(72.MHz())
    .pclk1(36.MHz())
    .freeze(&mut flash.acr);



    // ── 第 3 步：把 PA0 设成“复用推挽输出” ─────────────────────
    // 要做：
    //   ① afio = dp.AFIO.constrain()（要 mut）
    //   ② gpioa = dp.GPIOA.split()（要 mut）
    //   ③ pa0 = gpioa.pa0.into_alternate_push_pull(&mut gpioa.crl)
    // 思考：为什么 PA0 传的是 crl，而不是 crh？（提示：参考手册 GPIOx_CRL 管的是哪几个引脚）
    // ✏️ 在这里写：
    let mut afio = dp.AFIO.constrain();
    let mut gpioa = dp.GPIOA.split();
    let pa1 = gpioa.pa1.into_alternate_push_pull(&mut gpioa.crl);

    // ── 第 4 步：用 TIM2 产生 1 kHz PWM ─────────────────────────
    // 要做：
    //   ① pwm = dp.TIM2.pwm_hz::<Tim2NoRemap, _, _>(pa0, &mut afio.mapr, 1.kHz(), &clocks)
    //      （要 mut，因为后面要不停地改占空比）
    //   ② 打开通道 1：pwm.enable(Channel::C1)
    //   ③ 取得最大占空比：max = pwm.get_max_duty() as u32
    // 小实验：写完先别管呼吸，临时加一句 pwm.set_duty(Channel::C1, (max / 2) as u16);
    //         然后 cargo run --release --bin main1 烧进去，LED 应该是半亮、不闪。
    // ✏️ 在这里写：
    let mut pwm=dp.TIM2.pwm_hz::<Tim2NoRemap, _, _>(pa1, &mut afio.mapr, 1.kHz(), &clocks);
    pwm.enable(Channel::C2);
    let max = pwm.get_max_duty() as u32;
    
    

    // ── 第 5 步：创建延时器 ────────────────────────────────────
    // 要做：delay = cp.SYST.delay(&clocks)（要 mut）
    // 思考：为什么创建延时器需要传入 clocks？
    // ✏️ 在这里写：
    let mut delay =cp.SYST.delay(&clocks);


    loop {
        // ── 第 6 步：在死循环里写“渐亮 + 渐暗” ──────────────────
        // 要做：写两个 for 循环
        //   渐亮：for i in 0..=STEPS { ... }
        //   渐暗：for i in (0..=STEPS).rev() { ... }
        // 每次循环里做两件事：
        //   pwm.set_duty(Channel::C2, gamma(i, max));   设置亮度
        //   delay.delay_ms(STEP_MS);                     等一会儿
        // ✏️ 在这里写：
        for i in 0..=STEPS {
            pwm.set_duty(Channel::C2,gamma(i,max));
            delay.delay_ms(STEP_MS);

        }
        for i in (0..=STEPS).rev(){
             pwm.set_duty(Channel::C2,gamma(i,max));
            delay.delay_ms(STEP_MS);

        }

    }

    // ── 第 7 步：烧录运行 ──────────────────────────────────────
    // 在 pwm_led 目录执行：cargo run --release --bin main1
    // 看到 LED 呼吸就成功了！想烧回参考答案：cargo run --release --bin pwm_led
    //
    // ── 挑战题（可选） ───────────────────────────────────────
    //   A. 把 STEP_MS 改成 2 或 10，看看呼吸速度怎么变。
    //   B. 把 gamma(i, max) 换成线性的 (max * i / STEPS) as u16，对比两种亮度变化有什么不同。
    //   C. 换成 PA1 引脚：TIM2 通道 2 在 PA1 上。
    //      想一想要改哪几处（引脚、Channel::C1 → C2），LED 要改接到 PA1。
}
