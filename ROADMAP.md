# 开发计划 · 从 STM32F103 到智能车

**简体中文** · [English](ROADMAP.en.md) · [日本語](ROADMAP.ja.md) · [返回首页](README.md)

第一个里程碑是用按键切换 NUCLEO-C562RE 上的 LED 闪烁周期，并从电脑串口看到当前周期。随后用 ESP32-S3 代替电脑发送指令。智能车的工具链验证可以并行做。

下面按每周业余开发安排，周数是预估。勾选任务前，要能提供对应的提交、日志或测量记录。

## 第 1 周 · 固定可复现的起点

- [ ] 按首页命令重新构建 4 个示例。实板记录 PC13 翻转周期、PA0 / PA1 波形、Flash ID 和 OLED 照片。
- [ ] 将烧录脚本改成可配置路径，另开提交处理两个工程重名的问题。用全新克隆复查。
- [ ] 确认智能车主控完整料号、开发板版本、C 工程、编译器和调试器。先跑通厂商例程，再决定 Rust 目标。

## 第 2–3 周 · STM32C562RET6 底层库

**先验证依赖。** [Embassy 主分支](https://github.com/embassy-rs/embassy/blob/main/embassy-stm32/Cargo.toml) 列出了 `stm32c562re`，本次检查的 crates.io 版 `embassy-stm32 0.6.0` 和 `stm32-metapac 21.0.0` 不含这个特性。先用下方固定版本的寄存器访问包（PAC）做最小检查，再写自己的驱动。F103 的链接脚本、引脚和编译目标不能直接沿用。

```toml
[dependencies.stm32-metapac]
git = "https://github.com/embassy-rs/stm32-data-generated"
tag = "stm32-data-572c97f3ff76f10d11eb2d7cd4f131f25ce7da75"
features = ["stm32c562re"]
```

用 `cargo new --lib c562-pac-smoke` 建一个独立测试库，在 `Cargo.toml` 中追加上面的配置，将 `src/lib.rs` 替换为下方代码。

```rust
#![no_std]
pub fn check_peripherals() {
  let _ = (stm32_metapac::GPIOA, stm32_metapac::RCC, stm32_metapac::USART2);
}
```

```sh
cd c562-pac-smoke
rustup target add thumbv8m.main-none-eabihf
cargo check --target thumbv8m.main-none-eabihf
```

本次验证使用该标签的本地浅克隆（提交 `2e580e6`），以路径依赖通过了 `cargo check`。若 Cargo 拉取历史耗时过长，可在测试库的同级目录浅克隆此标签为 `pac-verify`，将上面的 `git` 和 `tag` 两行换成 `path = "../pac-verify/stm32-metapac"`。

- [ ] 单独验证启动代码、内存布局、链接与烧录。
- [ ] 驱动按 `rcc` → `gpio` → `timer` → `uart` 开发。先用复位时钟，时钟切换需设超时。把板级引脚映射留在单独的板级支持包（BSP）中。
- [ ] 依照 [UM3615](https://www.st.com/resource/en/user_manual/um3615-stm32c5-nucleo64-board-mb2213-stmicroelectronics.pdf) 核对 MB2213 的焊桥。默认 LD1 为 PA5（SB8 接通，高电平亮），B1 为 PC13，**这里只做带消抖的输入**。ST-LINK 虚拟串口默认使用 USART2 的 PA2 / PA3。
- [ ] 验收时，每按一次切换 500 ms / 1 000 ms 闪烁周期，串口输出周期值。复位三次，检查初始周期一致。随后再接 SPI Flash 和 I²C OLED，先做只读测试。

## 第 4–5 周 · ESP32-S3 与双向通信

首个目标是 STM32C562 ↔ ESP32-S3，建议先用 UART。先跑通板间通信，后续可让 ESP32-S3 通过 Wi-Fi 与电脑或手机交换数据。

- [ ] 参照 [esp-hal](https://docs.espressif.com/projects/rust/esp-hal/main/esp32s3/esp_hal/index.html) 搭建 ESP32-S3 的 Xtensa Rust 环境。记录板型、工具链版本、下载端口和一次复位日志，先单板串口回环。
- [ ] 选两端空闲串口，核对逻辑电平，交叉连接 TX / RX 并共地，避开 ST-LINK 的串口占用。初值为 115200、8N1。每行一条 ASCII 消息，以 LF 结束，最长 64 字节。
- [ ] ESP 发 `SET 7 PERIOD 500`，C562 回 `ACK 7 500`。按下 B1 后 C562 主动发 `EVENT 8 PERIOD 1000`，ESP 回 `ACK 8 1000`。序号用于配对，重复消息只重发应答。先用 LED 验证机制。
- [ ] 每个方向各测 100 次。记录成功次数和最大往返延迟。模拟非法周期、半包、重复包、拔线和重连。超时 200 ms 后最多重试两次，断线后保留本地按键控制。

## 第 6–8 周 · 英飞凌 TRAVEO 智能车

- [ ] **确定应用核。** 核对 TRAVEO 完整料号、内核、Rust 编译目标、C ABI 和浮点约定。例如 [TRAVEO T2G 启动说明](https://documentation.infineon.com/traveo/docs/lwy1680596932876) 中的 CYT2B 由 CM0+ 启动 CM4。若板卡与此相符，在 CM4 的 C 工程中链接 Rust 静态库，保留 CM0+ 的启动职责。其他型号按对应手册确定分工。
- [ ] **分清启动与运行。** 厂商启动文件和 C 工程负责复位、内存初始化、时钟及外设。C 的 `main` 先调用 Rust 的定长整数测试函数，验证返回值和链接映射，再交给常驻的 `rust_main`。Rust 通过 C ABI 调用板级读写接口。每个核分别保留厂商启动入口和向量表，Rust 侧用 `no_std` + `staticlib`，不重复定义复位入口。
- [ ] **先台架后落地。** Rust 依次接管编码器采样、速度闭环和转向。记录控制周期、目标与实测速度、饱和和超时。架空车轮验证异常停机、断联停机和手动停止，再做低速测试。

## PCB 与实验记录 · 随项目更新

建议每版单独建目录，例如 `hardware/car-controller/rev-a/`。以下为拟提交的文件，当前尚未上传板图。

| 目录或文件 | 保存内容 |
|---|---|
| `design/` | 可编辑的 EDA 工程、原理图、PCB、可分发的本地符号和封装库 |
| `preview/` | 原理图 PDF、正反面 PNG、实物照片 |
| `fab/` | 同一版的 Gerber、钻孔文件、BOM 和贴片坐标，打样前复核 |
| `README.md` | EDA 版本、板号、引脚表、供电要求、对应固件提交、已知问题和改版原因 |

发布前核对第三方素材授权，移除账号、订单、地址和密钥。代码和硬件分别注明许可。每次改版保留 ERC / DRC 检查结论及上电记录。

### 每次实验留下什么

复制下面的表头到实验记录，一行对应一次复现。AI 辅助编写的驱动要逐项核对寄存器偏移、时钟、复位值、写 1 清零位和 `unsafe` 前提。编译、链接和实板测试分开记录。

| 日期与提交 | 板号与接线 | 工具链与命令 | 预期 | 实测与证据 | 下次改动 |
|---|---|---|---|---|---|
| 待填 | — | — | — | 未测试 | — |
