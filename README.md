# growth-journal · 嵌入式 Rust 实验笔记

**简体中文** · [English](README.en.md) · [日本語](README.ja.md) · [开发计划](ROADMAP.md)

从点亮一颗 LED 开始，逐步用 Rust 驱动外设、连接两块开发板，再把控制逻辑搬到智能车上。这里记录实验代码、接线和复现方法，也会保留调试中遇到的问题。

**第一次来？** 只有 STM32F103C8T6 开发板就从 PC13 闪灯开始。有外接 SPI Flash 和 OLED，可以直接看最后一个实验。

## STM32C562RET6 · Rust 外设库

[c562 使用说明与源码](rust%20C562ret6_HLA) · [七个示例](rust%20C562ret6_HLA/examples) · [在自己的工程中引用](rust%20C562ret6_HLA/README.md#新建独立工程)

适用于 NUCLEO-C562RE，提供 GPIO、按键消抖、延时、PWM、ADC、串口、I²C 和 SPI。请单独打开库目录，使用该目录下的 Cortex-M33 编译配置。

## 现有实验 · STM32F103C8T6

下列四个目标已用 Rust 1.100.1 交叉编译通过（源码 `82a3fe1`）。表中是源码预期行为，实板结果待记录。

| 入口文件 | Cargo 目标 | 接线与预期现象 |
|---|---|---|
| [GPIO 闪灯](oled_stm32f103c8t6/src/main.rs) | `oled_stm32f103c8t6` | PC13 每 500 ms 翻转一次。目录名带 OLED，目前只控制 LED。 |
| [PWM 参考程序](pwm_led/src/main.rs) | `pwm_led` | PA0 · TIM2_CH1 · 1 kHz。占空比按平方曲线变化。 |
| [PWM 练习](pwm_led/src/main1.rs) | `main1` | PA1 · TIM2_CH2 · 1 kHz。占空比线性变化。 |
| [Flash 与 OLED](W25Q64%20STM32-led/src/main1.rs) | `main1` | 通过 SPI 读取 JEDEC ID，识别 W25Q64 / EN25Q64，在 OLED 上显示扫描结果。 |

### Flash 实验接线

[Flash 驱动](W25Q64%20STM32-led/src/W25Q64.rs) · [OLED 驱动](W25Q64%20STM32-led/src/oled.rs)

- SPI1 模式 0，CS → PA4，SCK → PA5，MISO → PA6，MOSI → PA7。
- OLED 使用软件 I²C，SCL → PB8，SDA → PB9。源码中的写地址字节 `0x78` 对应 7 位地址 `0x3C`。
- 识别成功后扫描 8 MiB。`Used` 统计值不等于 `0xFF` 的字节数，无法据此推断文件系统剩余空间。

> **保留 `WRITE_DEMO = false`。** 设为 `true` 后，命中 Winbond 判断分支会擦除地址 0 所在扇区，再写入 `RUST`。不要用存有重要数据的芯片做擦写实验。

## 本地构建

安装 Rust 和 rustup 后，在仓库根目录执行。以下三个 F103 工程独立构建，均使用 `no_std`、`stm32f1xx-hal` 和 8 MHz 外部时钟。下面的命令只编译，不烧录。

```sh
rustup target add thumbv7m-none-eabi

cd oled_stm32f103c8t6
cargo build --locked --release --bin oled_stm32f103c8t6

cd ../pwm_led
cargo build --locked --release --bin pwm_led
cargo build --locked --release --bin main1

cd "../W25Q64 STM32-led"
cargo build --locked --release --bin main1
```

两个目录都定义了 `main1`。Flash 工程沿用了包名 `pwm_led`，请核对当前目录和 `--bin`。烧录前要先替换各工程 `.cargo/config.toml` 中的本地路径 `E:/Rust/stm32-flash.ps1`，或用自己的烧录工具加载生成的 ELF。仓库没有附带该脚本。

## 接下来做什么

1. **STM32C562** · 在 NUCLEO-C562RE 上逐项验证库中的外设示例。
2. **ESP32-S3** · 记录 Rust 环境搭建和调试过程，先实现 STM32C562 ↔ ESP32-S3 双向通信。
3. **英飞凌 TRAVEO 智能车** · 保留 C 侧启动和板级初始化，让 Rust 接管应用主循环。
4. **PCB** · 随硬件版本整理原理图、布局、物料清单和上电记录。

[查看分阶段任务、验收条件与硬件资料清单 →](ROADMAP.md)

计划使用 AI 辅助编写部分驱动。每项底层改动都需要对照手册审查，并区分编译结果和实板验证。反馈问题时，请附上板卡型号、接线、提交号和实际输出。
