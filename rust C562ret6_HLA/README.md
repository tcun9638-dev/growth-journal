# c562 · STM32C562RET6 Rust 外设库

在 NUCLEO-C562RE 上写 Rust 程序，从 `c562::init()` 取得开发板资源，再用 `board.pa5.led()`、`board.time.delay_ms(500)` 等接口控制外设。应用层无需填写寄存器地址。

| 你要做什么 | 从哪里开始 |
| --- | --- |
| 先跑通一个例子 | [下载和编译](#下载和编译)，修改本目录的 [src/app.rs](src/app.rs) |
| 在自己的工程里调用 | [新建独立工程](#新建独立工程)，在自己的 `src/main.rs` 中写程序 |
| 查引脚、函数和接线 | [外设调用速查](#外设调用速查) · [七个独立示例](#七个独立示例) |

## 下载和编译

先安装 Git 和 Rust（含 rustup）。在 PowerShell 中执行以下命令。如果已经克隆仓库，直接进入库目录即可。

```powershell
git clone https://github.com/tcun9638-dev/growth-journal.git
Set-Location "growth-journal/rust C562ret6_HLA"
rustup target add thumbv8m.main-none-eabihf
cargo build --release --locked
cargo build --release --locked --example blink
```

首次编译需要下载依赖。请用 VS Code 单独打开 `rust C562ret6_HLA`，仓库根目录的调试配置用于 F103。这里的 **Ctrl+Shift+B** 只编译，烧录方法见[编译与查看结果](#编译与查看结果)。

库自带的 [src/main.rs](src/main.rs) 负责初始化，再调用 [src/app.rs](src/app.rs) 里的 `run(b: Board)`。在 `run` 里面直接使用 `b`，不要第二次调用 `init()`。驱动接口由 [src/lib.rs](src/lib.rs) 统一导出。切换示例时，无需修改驱动源码。

## 新建独立工程

库可以放在任意固定目录，多个应用共用一份。下面在库的旁边创建 `my_led`。从上一步的库目录执行，已有应用可直接对照文件清单配置。

```powershell
cargo new --bin --edition 2021 --vcs none ../my_led
New-Item -ItemType Directory -Path ../my_led/.cargo
Copy-Item .cargo/config.toml ../my_led/.cargo/config.toml
Copy-Item memory.x ../my_led/memory.x
Set-Location ../my_led
```

```text
my_led/
├── Cargo.toml          选择依赖来源
├── .cargo/config.toml  设置 Cortex-M33 编译目标和链接参数
├── memory.x            定义 Flash 和 RAM 布局
└── src/main.rs         写自己的应用
```

Cargo 不会从依赖库自动继承 [目标配置](.cargo/config.toml) 和 [内存布局](memory.x)。如果只想通过 Git 下载依赖，也可单独保存这两个文件到上面的位置。启动脚本 `link.x` 由 `cortex-m-rt` 提供。不要沿用旧点灯工程的自定义 `link.x`。

### 第一步　配置 Cargo.toml

用以下内容替换新建的 `my_led/Cargo.toml`。Git 地址填写仓库根地址，Cargo 会根据包名 `c562` 查找子目录。

```toml
[package]
name = "my_led"
version = "0.1.0"
edition = "2021"

[dependencies]
c562 = { git = "https://github.com/tcun9638-dev/growth-journal.git", branch = "main" }
cortex-m-rt = { version = "0.7", features = ["set-vtor"] }
panic-halt = "1.0"
```

如果想一边改库一边调试自己的程序，将上面的 `c562 = ...` **替换**为下面这行。两种来源只保留一种。

```toml
c562 = { path = "../rust C562ret6_HLA" }
```

相对路径以应用的 `Cargo.toml` 为起点。库放在其他位置时，把 `path` 改成实际路径即可。Git 方式会把版本锁在应用的 `Cargo.lock` 中，想升级时运行 `cargo update -p c562`。本地方式下修改库后重新编译应用即可。

### 第二步　编写 src/main.rs

下面是完整的闪灯程序。上电后 LD1 亮半秒、灭半秒，循环往复。

```rust
#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

#[entry]
fn main() -> ! {
    // 初始化一次，取得引脚、计时器等资源。
    let board = c562::init().unwrap();

    // PA5 连接板载 LD1。led() 已经将它设为高电平输出。
    let mut led = board.pa5.led();

    loop {
        board.time.delay_ms(500);
        led.toggle(); // 每次翻转后，硬件会保持新的输出电平。
    }
}
```

### 第三步　编译并切换到按键控制

在 `my_led` 目录运行 `cargo build --release`。生成的 ELF 位于 `target/thumbv8m.main-none-eabihf/release/my_led`。要改成按一下 B1 切换一次灯，保留上面创建 `led` 的代码，用下面这段替换整个 `loop`。

```rust
let mut key = board.pc13.button();
loop {
    if key.pressed() {
        led.toggle();
    }
    board.time.delay_ms(1); // 每毫秒检查一次，库内完成按键消抖。
}
```

后文示例将 `board` 简写成 `b`。在自己的 `main` 里粘贴时，把 `b.` 改成 `board.` 即可。一个引脚只能交给一个外设。使用 PA5 做 SPI 时钟或 PWM 前，请移除 `board.pa5.led()`。

## 库自带的按键程序

默认按 [NUCLEO-C562RE 板卡手册 UM3615，第 7.8、7.9 节](https://www.st.com/resource/en/user_manual/um3615-stm32c5-nucleo64-board-mb2213-stmicroelectronics.pdf) 接线。程序上电后让绿色 LD1 闪两次，再等蓝色 B1。按一下灯亮，再按一下灯灭，长按不会连续切换。只有把固件写进板子后才会看到这些现象。

## 从点灯开始

把 [src/app.rs](src/app.rs) 的内容换成下面这段，就是一个每半秒切换一次的闪灯程序。也可以直接编译 [blink](examples/blink.rs)，不用改主程序。

```rust
use c562::Board;

pub fn run(b: Board) -> ! {
    let mut led = b.pa5.led();
    loop {
        b.time.delay_ms(500);
        led.toggle();
    }
}
```

- `b` 是 [main.rs](src/main.rs) 调用一次 `c562::init()` 后交给你的板子资源，不用在 `run` 里重复初始化。
- `let mut led` 表示接下来要改变灯的状态。`.led()` 把引脚变成推挽输出并预置高电平。板载 LD1 高电平亮。
- `led.on()`、`led.off()`、`led.toggle()` 对应亮、灭、翻转。`led.is_on()` 查看程序最后输出的电平，无法判断灯珠是否损坏。
- `loop` 表示一直循环，`-> !` 表示这个函数不会返回。

## 编译与查看结果

在这个目录的 PowerShell 终端执行。VS Code 的 **Ctrl+Shift+B** 也可以编译主程序。

```powershell
cargo build --release --locked --offline
cargo build --release --example breathing --locked --offline
cargo firmware --locked --offline
cargo test-pc --locked --offline
.\tools\export.ps1
```

从上到下依次是编译主程序、单独编译呼吸灯、编译主程序和全部示例、运行电脑模拟测试、重新编译并导出所有 ELF 和 HEX。只需执行你要用的一条。导出脚本优先查找本机 STM32CubeIDE 2.2.0 的 Arm 工具，找不到时使用 PATH 里的 `arm-none-eabi-objcopy.exe`。

主程序的 Cargo 产物是 `target/thumbv8m.main-none-eabihf/release/c562`，这是没有扩展名的 ELF。**要刷新 `target/firmware` 里的文件，请在修改代码后重新执行导出脚本**。主程序对应 `c562.hex`，示例用各自的文件名。每个文件是一套独立固件。以上命令都不会写板。

需要上板时，先确认允许覆盖当前程序，结束占用同一探针的调试会话，再在 STM32CubeProgrammer 选 ST-LINK 和 SWD，连接并核对目标。选择一个 HEX 文件，确认地址从 `0x08000000` 开始，选写入后校验并复位。此工程按独立启动布局编译，若要保留用户引导程序，需先调整分区。

## 外设调用速查

下面的片段放在 `run(b: Board)` 里。每一行独立示范，使用相同引脚的几行不能一起复制。函数返回 `Result` 时，示例用 `.unwrap()` 便于入门，失败时会停住。对可能掉线的外设，按后面的例子处理错误。

| 功能 | 取得对象 | 日常调用 |
| --- | --- | --- |
| 板载灯 | `let mut led = b.pa5.led();` | `led.toggle();` |
| 普通输出，初始低 | `let mut out = b.pb14.output(c562::Level::Low);` | `out.high();` 或 `out.low();` |
| 上拉输入 | `let pin = b.pb13.input(c562::Pull::Up);` | `pin.is_low()`，也可用 `Pull::Down` 或 `Pull::None` |
| 外接按键，按下接地 | `let mut key = b.pb13.button_active_low();` | `key.pressed()` 每次按下只触发一次 |
| 板载 B1，按下为高 | `let mut key = b.pc13.button();` | `key.is_down()` 读即时状态，`key.pressed()` 消抖后触发 |
| 延时 | `b.time` 已就绪 | `b.time.delay_us(50);` 或 `b.time.delay_ms(500);` |
| 非阻塞定时 | `let mut t = b.time.every_ms(500).unwrap();` | `if t.ready() { led.toggle(); }` |
| 串口 2 | `let mut u = c562::uart2(b.pa2,b.pa3,115_200).unwrap();` | `u.print("Hello\r\n").unwrap();`、`u.try_read()`、`u.read_byte(1000)` |
| PWM 输出 | `let mut p = b.tim1.pwm(b.pa8,1_000).unwrap();` | `p.set_percent(30).unwrap();` 或 `p.off();` |
| 板载呼吸灯 | `let mut p = b.tim1.pwm_led(b.pa5,1_000).unwrap();` | `p.set_percent(75).unwrap();` |
| 50 Hz 脉冲 | `let mut p = b.tim1.pwm(b.pa8,50).unwrap();` | `p.set_pulse_us(1_500).unwrap();` |
| 模拟输入 | `let mut a = b.adc1.open().unwrap(); let mut pin = b.pa0.analog();` | `a.read(&mut pin)` 或 `a.read_mv(&mut pin,3300)` |
| 硬件 I²C1 | `let mut bus = c562::i2c1(b.pb6,b.pb7);` | `bus.write(addr, &data)`、`bus.read(addr, &mut buf)`、`bus.write_read(addr, &cmd, &mut buf)` |
| 硬件 SPI1 | `let mut s = c562::spi1(b.pa5,b.pa6,b.pa7,2_000_000,c562::MODE_0).unwrap();` | `s.write(&data)` 或 `s.transfer_in_place(&mut data)`，片选见 [spi_id](examples/spi_id.rs) |

想同时输出两路 PWM，用 `let (mut a, mut c) = b.tim1.pwm_pair(b.pa8, b.pa5, 1_000).unwrap();`。两路共用 1 kHz，可以分别调用 `a.set_percent(25).unwrap();` 和 `c.set_percent(75).unwrap();`。

### 一边闪灯，一边读按键

用 `delay_ms(500)` 时主循环会停半秒，可能错过短按。把周期判断放进循环后，就能每毫秒检查一次按键。下面的代码可直接替换 `src/app.rs`。

```rust
use c562::Board;

pub fn run(b: Board) -> ! {
    let mut led = b.pa5.led();
    let mut key = b.pc13.button();
    let mut timer = b.time.every_ms(500).unwrap();
    let mut blinking = true;
    loop {
        if key.pressed() {
            blinking = !blinking;
        }
        if timer.ready() && blinking {
            led.toggle();
        }
        b.time.delay_ms(1);
    }
}
```

### 看懂串口返回值

```rust
let mut uart = c562::uart2(b.pa2, b.pa3, 115_200).unwrap();
loop {
    match uart.try_read() {
        Ok(Some(byte)) => { uart.write(&[byte]).unwrap(); }
        Ok(None) => {} // 没收到，循环可以继续做别的事
        Err(_) => {}   // 演示丢掉错误字节。实际程序可以记录错误次数。
    }
}
```

## 七个独立示例

| 示例 | 接线和观察方法 |
| --- | --- |
| [blink](examples/blink.rs) | 无外接设备。PA5 每 500 ms 翻转，完整亮灭周期 1 秒。 |
| [gpio](examples/gpio.rs) | PB13 输入、PB14 和 PB15 输出。外接按键按下接地，PB14 跟随按键，PB15 独立闪烁。外接 LED 需串限流电阻。 |
| [breathing](examples/breathing.rs) | 无外接设备。PA5 输出 1 kHz PWM，板载灯约两秒完成一轮明暗变化。 |
| [uart_echo](examples/uart_echo.rs) | PA2 发、PA3 收。打开 ST-LINK 虚拟串口，115200、8 数据位、无校验、1 停止位。输入一个字节会回显并切换灯。 |
| [adc_voltage](examples/adc_voltage.rs) | PA0 对应 A0，接 3.3 V 电位器中间脚，两端接 GND、3.3 V。串口每 250 ms 输出一次毫伏值。 |
| [i2c_oled](examples/i2c_oled.rs) | 128×64 SSD1306，SCL 接 PB6、SDA 接 PB7、共地，信号线需上拉到 3.3 V。成功显示 C562，通信失败时 LD1 快闪重试。地址用 `0x3C`，个别模块用 `0x3D`。 |
| [spi_id](examples/spi_id.rs) | 3.3 V SPI Flash 的 CS、CLK、DO、DI 依次接 PA4、PA5、PA6、PA7，电源和地按模块规格接好。串口输出 3 字节 JEDEC ID。示例只读，全部为 00 或 FF 时先检查接线和片选。 |

**引脚要点**　PA5 同时接板载灯和 SPI 时钟，还能作 TIM1 第 3 路输出，一次只能选一个用途。蓝色按键 B1 按下时 PC13 为高，本库只允许 PC13 输入。PA13、PA14 留给 SWD。此板的 PB8/PB9 可能接 CAN 收发器，旧 F103 工程的 OLED 接线需要改到 PB6/PB7。板载连接以 [UM3615](https://www.st.com/resource/en/user_manual/um3615-stm32c5-nucleo64-board-mb2213-stmicroelectronics.pdf) 和实际焊桥为准。

## 为什么不用再写寄存器

1. **启动与引脚**　`cortex-m-rt` 负责启动向量、初始化 RAM、启用浮点单元，然后进入 `main`。库检查复位时钟，打开 GPIO 时钟。调用 `.output()` 或 `.input()` 会设置引脚模式。Rust 把引脚所有权交给外设，重复占用时会在编译阶段报错。
2. **计时与消抖**　复位时 HSI 经三分频得到 48 MHz，TIM2 再分成每微秒计一次。延时等待计数差，`ready()` 只检查是否到期。计数约 71.6 分钟回绕一次，库用回绕减法处理。按键要每 1～5 ms 轮询，连续稳定 20 ms 才确认一次按下。
3. **PWM 与采样**　TIM1 不断重复计数，每个周期前一段输出高电平。30% 表示每周期约三成时间为高电平，硬件自动重复。ADC1 先校准，再把模拟电压转成 0～4095。毫伏估算值等于读数乘以参考电压再除以 4095。输入保持在 GND 到实际 VREF+ 范围内，代码里的 3300 需要按实测值调整。
4. **串口与总线**　USART 按波特率收发字节。I²C 使用 7 位地址，库会自动左移，读传感器寄存器可以用 `write_read` 连续完成。SPI 在发送时同步收取数据，`with_cs` 会在传输前拉低片选并在返回时拉高，即使传输返回错误也会释放片选。

## 范围与排查

- 本版是裸机轮询驱动，使用芯片复位后的 48 MHz 时钟，TIM2 专用于计时。没有加入 144 MHz 切换、DMA、中断收发和 RTOS。串口长时间不读可能溢出。不要先调用 C 工程的 144 MHz 初始化再运行本库。
- `Error::Clock` 表示时钟设置不符合预期或计时器没走。重复初始化返回 `AlreadyTaken`。`Timeout` 表示等不到外设就绪。`Nack` 常见于 I²C 设备没应答。`Overrun` 表示数据来不及读。需要用 `match` 处理时可参考 [adc_voltage](examples/adc_voltage.rs)。
- ADC1 支持 PA0～PA7 和 PC0～PC3。I²C1 采用标准模式，目标约 100 kHz，实际频率受上拉和线路影响。SPI1 支持模式 0～3，8 位、高位先发。传入频率上限后自动选不超过它的硬件分频，`s.hz()` 可看计算值。
- GPIO、延时、PWM、I²C 和 SPI 总线实现了 `embedded-hal 1.0` 的对应接口。需要独立 SPI 设备的驱动还要配置片选。

芯片资源和引脚依据 [STM32C562 数据手册 DS14927](https://www.st.com/resource/en/datasheet/stm32c562re.pdf)，外设时序参考 [参考手册 RM0522](https://www.st.com/resource/en/reference_manual/rm0522-stm32c5-series-armbased-32bit-mcus-stmicroelectronics.pdf)。
