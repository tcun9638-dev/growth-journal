# growth-journal · Embedded Rust lab notes

[简体中文](README.md) · **English** · [日本語](README.ja.md) · [Development plan](ROADMAP.en.md)

I started with a single LED. The next steps are to write peripheral drivers, connect two boards and run a smart car’s control loop in Rust. This journal collects the code, wiring, reproduction steps and debugging notes.

**Where to start** — With just an STM32F103C8T6 board, try the PC13 blink example. If you have an external SPI flash chip and an OLED, skip to the last experiment.

## Current experiments · STM32F103C8T6

All four examples cross-compiled with Rust 1.100.1 at `82a3fe1`. The table describes expected behavior. Bench results are pending.

| Entry point | Cargo binary | Pin and expected behavior |
|---|---|---|
| [GPIO blink](oled_stm32f103c8t6/src/main.rs) | `oled_stm32f103c8t6` | PC13 toggles every 500 ms. The folder name mentions OLED, but this program only blinks an LED. |
| [Reference PWM](pwm_led/src/main.rs) | `pwm_led` | PA0 · TIM2_CH1 · 1 kHz with a quadratic duty ramp. |
| [PWM exercise](pwm_led/src/main1.rs) | `main1` | PA1 · TIM2_CH2 · 1 kHz with a linear duty ramp. |
| [Flash and OLED](W25Q64%20STM32-led/src/main1.rs) | `main1` | Read the JEDEC ID over SPI, recognize W25Q64 / EN25Q64 and display scan results on the OLED. |

### Flash wiring

[Flash driver](W25Q64%20STM32-led/src/W25Q64.rs) · [OLED driver](W25Q64%20STM32-led/src/oled.rs)

- SPI1 mode 0, CS → PA4, SCK → PA5, MISO → PA6, MOSI → PA7.
- Software I²C for the OLED, SCL → PB8, SDA → PB9. The write byte `0x78` corresponds to the 7-bit address `0x3C`.
- Once the ID matches, the program scans 8 MiB. `Used` counts bytes other than `0xFF`. It cannot tell how much space a filesystem has left.

> **Keep `WRITE_DEMO = false`.** When enabled, the Winbond branch erases the sector containing address 0 and writes `RUST`. Use a spare chip for write tests.

## Build locally

Install Rust with rustup and start in the repository root. Each project builds independently and uses `no_std`, `stm32f1xx-hal` and an 8 MHz external clock. These commands build firmware without flashing it.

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

Two directories define `main1`. The flash project still uses the package name `pwm_led`, so check both the directory and `--bin`. Before flashing, replace the local runner path `E:/Rust/stm32-flash.ps1` in each project's `.cargo/config.toml` or load the ELF with your own programmer. The script is absent from this repository.

## Next steps

1. **STM32C562** · Build a low-level Rust library on the NUCLEO-C562RE, starting with GPIO, clocks and serial I/O.
2. **ESP32-S3** · Document the Rust setup and debugging process, then bring up two-way communication between STM32C562 and ESP32-S3.
3. **Infineon TRAVEO smart car** · Keep startup and board initialization on the C side and hand the application loop to Rust.
4. **PCB** · Track schematics, layouts, bills of materials and initial power-on notes by board revision.

[See milestones, acceptance tests and hardware files →](ROADMAP.en.md)

I plan to use AI to draft parts of the drivers. Low-level changes need a manual check against the reference documents. Build results and bench tests will be recorded separately. When reporting an issue, include the board, wiring, commit and observed output.
