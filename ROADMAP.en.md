# Development plan · From STM32F103 to a smart car

[简体中文](ROADMAP.md) · **English** · [日本語](ROADMAP.ja.md) · [Back to the project](README.en.md)

The first milestone is to change the NUCLEO-C562RE blink period with its button and report the period to a PC over serial. The ESP32-S3 will then send commands in place of the PC. The car toolchain can be evaluated in parallel.

The weeks below are estimates for part-time work. Check off a task once there is a commit, log or measurement to support it.

## Week 1 · Establish a reproducible baseline

- [ ] Rebuild the four examples from the README. Measure the PC13 toggle interval, capture PA0 / PA1 waveforms and record the flash ID and an OLED photo.
- [ ] Make the flash runner configurable. Resolve the duplicate package names in a separate commit and check a fresh clone.
- [ ] Identify the car MCU, board revision, C project, compiler and debugger. Run the vendor sample before choosing a Rust target.

## Weeks 2–3 · Low-level library for STM32C562RET6

**Check dependencies first.** [Embassy main](https://github.com/embassy-rs/embassy/blob/main/embassy-stm32/Cargo.toml) lists `stm32c562re`. The crates.io releases inspected here, `embassy-stm32 0.6.0` and `stm32-metapac 21.0.0`, lack that feature. Start with the pinned peripheral access crate (PAC) below and write drivers on top. The F103 linker script, pin assignments and target need to be replaced.

```toml
[dependencies.stm32-metapac]
git = "https://github.com/embassy-rs/stm32-data-generated"
tag = "stm32-data-572c97f3ff76f10d11eb2d7cd4f131f25ce7da75"
features = ["stm32c562re"]
```

Create a separate test library with `cargo new --lib c562-pac-smoke`. Append the dependency above to `Cargo.toml` and replace `src/lib.rs` with this code.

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

The check passed with a shallow checkout of this tag (commit `2e580e6`) as a local path dependency. If fetching history takes too long, shallow-clone that tag into `pac-verify` next to the test library and replace both `git` and `tag` with `path = "../pac-verify/stm32-metapac"`.

- [ ] Verify startup, memory layout, linking and flashing separately.
- [ ] Implement `rcc` → `gpio` → `timer` → `uart`. Start on the reset clock and bound clock-switch waits. Isolate pin assignments in a board support package (BSP).
- [ ] Check MB2213 solder bridges against [UM3615](https://www.st.com/resource/en/user_manual/um3615-stm32c5-nucleo64-board-mb2213-stmicroelectronics.pdf). With the default wiring, LD1 is on PA5 (SB8 closed, active high). B1 uses PC13 as a **debounced input only**. The ST-LINK virtual COM port uses USART2 on PA2 / PA3.
- [ ] Each press should alternate between 500 ms and 1,000 ms blink periods and print the new period over serial. Check the same initial period across three resets. Next, try SPI flash and an I²C OLED with flash writes disabled.

## Weeks 4–5 · ESP32-S3 and two-way communication

The first link connects the STM32C562 and ESP32-S3. Start with UART. A later Wi-Fi bridge could connect the ESP32-S3 to a PC or phone.

- [ ] Set up Xtensa Rust for ESP32-S3 using [esp-hal](https://docs.espressif.com/projects/rust/esp-hal/main/esp32s3/esp_hal/index.html). Record board, toolchain version, flash port and a reset log. Start with a local UART loopback.
- [ ] Use available UARTs with compatible logic levels, cross TX / RX and share ground. Avoid the ST-LINK serial connection. Start at 115200 baud, 8N1, with one LF-terminated ASCII message per line, up to 64 bytes.
- [ ] ESP sends `SET 7 PERIOD 500` and C562 replies `ACK 7 500`. A B1 press makes C562 send `EVENT 8 PERIOD 1000` and ESP replies `ACK 8 1000`. Pair messages by sequence number. For a duplicate, resend only the acknowledgment. Test with the LED first.
- [ ] Run 100 exchanges in each direction. Record successes and maximum round-trip time. Test invalid periods, partial messages, duplicates, disconnection and recovery. Retry at most twice after 200 ms timeouts. Keep local button control when disconnected.

## Weeks 6–8 · Infineon TRAVEO smart car

- [ ] **Identify the application core.** Verify the full TRAVEO part number, core, Rust target, C ABI and floating-point conventions. For example, the [TRAVEO T2G guide](https://documentation.infineon.com/traveo/docs/lwy1680596932876) shows CM0+ starting CM4 on CYT2B. For that configuration, link the Rust static library into the CM4 C project and keep CM0+ startup intact. Check the relevant manual for other parts.
- [ ] **Hand over at a single entry point.** Vendor startup files and C handle reset, memory initialization, clocks and peripherals. Have C `main` call a Rust function with fixed-width integers first. Check its return value and the linker map, then transfer control to a persistent `rust_main`. Rust uses a C ABI for board I/O. Keep each core’s vendor startup and vector table. Use a `no_std` Rust `staticlib` without another reset handler.
- [ ] **Bench-test first.** Move encoder sampling, closed-loop speed control and steering to Rust in that order. Log loop timing, target and measured speed, saturation and timeouts. With the wheels lifted, check stops on fault, link loss and manual input before low-speed driving.

## PCB files and lab records · Ongoing

Keep each revision in its own folder, for example `hardware/car-controller/rev-a/`. This is a proposed layout. Board files have yet to be added.

| Path | Contents |
|---|---|
| `design/` | Editable EDA project, schematic, layout and redistributable symbol and footprint libraries |
| `preview/` | Schematic PDF, front and back PNGs, assembled board photos |
| `fab/` | Matching Gerbers, drill files, BOM and pick-and-place data, reviewed before fabrication |
| `README.md` | EDA version, board revision, pinout, supply requirements, firmware commit, known issues and reasons for changes |

Check rights to third-party assets. Remove account data, orders, addresses and secrets before publishing. Specify licenses separately for software and hardware. Keep ERC / DRC results and power-on notes for each revision.

### What to record

Copy this header for each experiment. For AI-assisted drivers, review register offsets, clocks, reset values, write-one-to-clear bits and the preconditions of each `unsafe` block. Track compilation, linking and board tests separately.

| Date and commit | Board and wiring | Toolchain and command | Expected | Observed and evidence | Next change |
|---|---|---|---|---|---|
| Pending | — | — | — | Untested | — |
