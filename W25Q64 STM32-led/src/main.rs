//! STM32F103C8T6 (Blue Pill) 硬件 PWM 呼吸灯
//!
//! 效果：LED 在约 2 秒内由暗到亮、再由亮到暗，循环往复，像“呼吸”一样。
//!
//! 原理：PWM（脉宽调制）就是让引脚飞快地反复“开、关”。
//!   开的时间占一个周期的比例叫“占空比”(duty)。
//!   频率足够高（这里 1 kHz，每秒 1000 次）时人眼看不出闪烁，
//!   只会觉得：占空比越大 → 越亮；占空比越小 → 越暗。
//!   我们让定时器 TIM2 的硬件自动产生这个波形，CPU 只负责隔一会儿改一下占空比。
//!
//! 接线：PA0 -> 220Ω~1kΩ 电阻 -> LED 长脚(正极)，LED 短脚(负极) -> GND。
//! （板载 PC13 小灯没有连到任何定时器通道，无法用硬件 PWM，所以要外接一颗 LED。）
//!
//! 烧录：插好 ST-Link 后在本目录执行 `cargo run --release`。
//!
//! 说明：以 `//!` 开头的是“整个文件”的文档注释，`///` 是“下面这一项”的文档注释，
//!       `//` 是普通注释。

// ───────────── 两个“特殊声明”，单片机 Rust 程序基本都有 ─────────────

// `#![...]` 是作用于整个程序的“属性”（attribute），用来告诉编译器一些特殊要求。
//
// no_std：不使用 Rust 标准库 std。
//   std 依赖操作系统（文件、线程、堆内存等），而单片机上没有操作系统，
//   所以只能用精简的核心库 core。这也意味着没有 println!、没有 Vec 等。
#![no_std]
// no_main：不使用普通程序的 main 入口。
//   电脑上的程序由操作系统启动；单片机上电后由启动代码先初始化内存，
//   再跳到我们指定的函数——这个函数用下面的 #[entry] 标记。
#![no_main]

// ───────────── 引入要用到的东西（相当于 C 的 #include） ─────────────

// `use` 把别的库（crate）里的名字引入当前文件，后面就能直接写短名字。
// cortex-m-rt：Cortex-M 内核的启动代码，`entry` 用来标记程序入口函数。
use cortex_m_rt::entry;

// panic 是 Rust 里“程序遇到无法继续的错误”（比如 unwrap 失败）时的处理方式。
// no_std 程序必须自己指定 panic 时做什么；panic_halt 的做法是：原地死循环停住。
// `as _` 表示“只需要把这个库链接进来，不直接用它里面的名字”。
use panic_halt as _;

// stm32f1xx-hal：STM32F1 系列的“硬件抽象层”(HAL)，
// 把直接读写寄存器包装成好用、安全的函数。花括号里一次引入多个名字。
use stm32f1xx_hal::{
    pac,         // Peripheral Access Crate：芯片所有外设寄存器的底层描述
    prelude::*,  // `*` 表示全部引入：一组常用的 trait（例如 8.MHz()、.split() 这类写法都靠它）
    timer::{Channel, Tim2NoRemap}, // PWM 通道编号；TIM2 引脚“不重映射”(用默认引脚 PA0~PA3)
};

// ───────────── 常量：想调整呼吸效果就改这里 ─────────────

// `const` 定义编译期常量，名字习惯全大写；`: u32` 是类型（32 位无符号整数）。
// Rust 要求常量必须写明类型。

/// 从最暗到最亮分成多少级。级数越多，亮度变化越细腻。
const STEPS: u32 = 200;
/// 每一级停留多少毫秒。
/// 一次完整呼吸 ≈ 2(亮+暗) × 200 级 × 5 ms = 2000 ms = 2 秒。改大就呼吸得更慢。
const STEP_MS: u32 = 5;

// ───────────── 程序入口 ─────────────

// `#[entry]` 标记：上电后启动代码执行完，就跳进这个函数。
// `fn main() -> !`：函数返回类型是 `!`（读作 never），意思是“这个函数永远不会返回”。
// 单片机程序没有“退出”可言，最后一定是一个死循环 loop。
#[entry]
fn main() -> ! {
    // ── 第 1 步：拿到外设的“所有权” ──
    //
    // `let` 声明变量。Rust 的变量默认不可修改；要修改的变量得写 `let mut`。
    //
    // cp = Cortex-M 内核自带的外设（例如 SysTick 系统定时器）
    // dp = STM32 芯片的外设（GPIO、定时器、时钟 RCC 等）
    //
    // take() 返回 Option 类型：第一次调用得到 Some(外设)，再调用就得到 None。
    // 这样保证整个程序里每个外设只有一个“主人”，避免两处代码同时乱改寄存器。
    // `.unwrap()` 意思是“我确定这里一定有值，直接取出来；万一没有就 panic”。
    let cp = cortex_m::Peripherals::take().unwrap();
    let dp = pac::Peripherals::take().unwrap();

    // ── 第 2 步：配置系统时钟 ──
    //
    // `.constrain()` 把底层寄存器块“包装”成 HAL 提供的安全接口。
    // 注意：dp.FLASH 被“移动”(move) 进了 flash，之后不能再直接用 dp.FLASH——
    // 这就是 Rust 的“所有权”机制，防止同一个硬件被两处同时操作。
    let mut flash = dp.FLASH.constrain();
    let rcc = dp.RCC.constrain();

    // 下面这种 a.b().c().d() 一路点下去的写法叫“链式调用”，每一步设置一项。
    //   use_hse(8.MHz())：使用板子上的 8 MHz 外部晶振（HSE）
    //   sysclk(72.MHz())：经过 PLL 倍频，让 CPU 跑在最高的 72 MHz
    //   pclk1(36.MHz())：APB1 总线最高只能 36 MHz（TIM2 挂在 APB1 上，
    //                    但硬件会自动把定时器时钟翻倍回 72 MHz）
    //   freeze(...)：把以上设置真正写进硬件并“冻结”。
    //                CPU 跑得快时，读 Flash 需要多等几个周期，所以要传入 flash.acr；
    //                `&mut` 表示“临时借给它、并允许它修改”。
    // 返回的 clocks 记录了最终各路时钟频率，后面算 PWM 频率和延时都要用。
    // `8.MHz()` 能这么写，是因为上面引入的 prelude 给数字加了这个方法。
    let clocks = rcc
        .cfgr
        .use_hse(8.MHz())
        .sysclk(72.MHz())
        .pclk1(36.MHz())
        .freeze(&mut flash.acr);

    // ── 第 3 步：配置引脚 ──
    //
    // AFIO：负责“引脚复用功能”的外设，配置定时器 PWM 输出时需要它。
    let mut afio = dp.AFIO.constrain();
    // `.split()` 把 GPIOA 拆成 pa0、pa1 ... pa15 各自独立的引脚对象，
    // 这样每个引脚可以分别交给不同的代码使用。
    let mut gpioa = dp.GPIOA.split();

    // 把 PA0 设为“复用推挽输出”：引脚不再由我们手动拉高拉低，
    // 而是交给定时器 TIM2 的通道 1 (CH1) 自动输出 PWM 波形。
    // crl 是控制 PA0~PA7 模式的寄存器（PA8~PA15 用 crh），所以这里要传 &mut gpioa.crl。
    let pa0 = gpioa.pa0.into_alternate_push_pull(&mut gpioa.crl);

    // ── 第 4 步：用 TIM2 产生 1 kHz 的 PWM ──
    //
    // `pwm_hz::<Tim2NoRemap, _, _>` 中的 `::<...>` 叫“turbofish”，用来手动指定泛型参数：
    //   Tim2NoRemap 表示 TIM2 使用默认引脚（不重映射）；
    //   `_` 表示“这个类型让编译器自己推断”。
    // 参数：用哪个引脚、AFIO 的映射寄存器、PWM 频率、时钟信息。
    // HAL 会根据 72 MHz 和 1 kHz 自动算出定时器的分频和计数值。
    let mut pwm = dp
        .TIM2
        .pwm_hz::<Tim2NoRemap, _, _>(pa0, &mut afio.mapr, 1.kHz(), &clocks);

    // 打开通道 1 的输出（Channel::C1 对应 PA0）。
    pwm.enable(Channel::C1);

    // 占空比的最大值 = 定时器一个周期的计数值（具体数值由 HAL 按频率算出）。
    //   set_duty(0)   → 一直关，LED 熄灭
    //   set_duty(max) → 一直开，LED 最亮
    // get_max_duty() 返回 u16（16 位整数），`as u32` 把它转成 u32，
    // 方便后面做乘法时不溢出。Rust 不会自动转换整数类型，必须用 `as` 明确写出来。
    let max = pwm.get_max_duty() as u32;

    // 用内核自带的 SysTick 定时器做一个毫秒级延时器（需要知道 CPU 频率，所以传 clocks）。
    let mut delay = cp.SYST.delay(&clocks);

    // ── 第 5 步：主循环，不断“渐亮 → 渐暗” ──
    //
    // `loop` 是无条件死循环，相当于 C 的 while(1)。
    loop {
        // 渐亮：`0..=STEPS` 是一个范围，i 依次取 0, 1, 2, ..., 200（`..=` 包含右端点）。
        for i in 0..=STEPS {
            pwm.set_duty(Channel::C1, gamma(i, max)); // 设置当前亮度
            delay.delay_ms(STEP_MS);                  // 停一会儿，再进入下一级
        }
        // 渐暗：`.rev()` 把范围倒过来，i 依次取 200, 199, ..., 0。
        for i in (0..=STEPS).rev() {
            pwm.set_duty(Channel::C1, gamma(i, max));
            delay.delay_ms(STEP_MS);
        }
    }
}

// ───────────── 辅助函数 ─────────────

/// 把“第 i 级”换算成真正写进定时器的占空比数值。
///
/// 为什么不直接线性换算 `max * i / STEPS`？
/// 因为人眼对亮度的感觉是非线性的：在暗的时候很敏感，在亮的时候很迟钝。
/// 线性变化会让人觉得“一下子就亮了，然后半天没变化”。
/// 用平方曲线（i² / STEPS²）让开头增长得慢、后面增长得快，看起来就均匀顺滑。
///
/// 参数：i = 当前级数(0..=STEPS)，max = 最大占空比
/// 返回：u16，因为 set_duty 需要 16 位整数。
fn gamma(i: u32, max: u32) -> u16 {
    // 先乘后除，避免整数除法把小数部分丢掉导致精度损失。
    // 最大中间值约 65535 × 200 × 200 ≈ 26 亿，没超过 u32 上限（约 42.9 亿），不会溢出。
    // Rust 函数里最后一个表达式（不带分号）就是返回值，不用写 return。
    (max * i * i / (STEPS * STEPS)) as u16
}
