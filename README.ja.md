# growth-journal · 組み込み Rust 実験ノート

[简体中文](README.md) · [English](README.en.md) · **日本語** · [開発計画](ROADMAP.ja.md)

LED の点滅から始めて、Rust で周辺機器を制御し、2 枚のボードをつなぎ、最終的にはスマートカーの制御ループを動かすことを目指しています。実験コードや配線、再現手順に加えて、デバッグでつまずいた点も記録していきます。

**初めての方へ**　STM32F103C8T6 ボードだけで試すなら PC13 の点滅から、外付け SPI フラッシュと OLED があれば最後の実験から始められます。

## 現在の実験 · STM32F103C8T6

4 つのサンプルは Rust 1.100.1 でクロスコンパイル済みです（`82a3fe1`）。表はコードから読み取れる想定動作です。実機の測定結果は今後記録します。

| エントリーポイント | Cargo のバイナリ名 | 配線と想定動作 |
|---|---|---|
| [GPIO 点滅](oled_stm32f103c8t6/src/main.rs) | `oled_stm32f103c8t6` | PC13 の出力を 500 ms ごとに反転。ディレクトリ名に OLED とありますが、現在は LED の点滅のみです。 |
| [PWM の参考例](pwm_led/src/main.rs) | `pwm_led` | PA0 · TIM2_CH1 · 1 kHz。デューティ比を二次曲線に沿って変化させます。 |
| [PWM の練習](pwm_led/src/main1.rs) | `main1` | PA1 · TIM2_CH2 · 1 kHz。デューティ比を直線的に変化させます。 |
| [フラッシュと OLED](W25Q64%20STM32-led/src/main1.rs) | `main1` | SPI で JEDEC ID を読み、W25Q64 / EN25Q64 を判別してスキャン結果を OLED に表示します。 |

### フラッシュ実験の配線

[フラッシュドライバー](W25Q64%20STM32-led/src/W25Q64.rs) · [OLED ドライバー](W25Q64%20STM32-led/src/oled.rs)

- SPI1 モード 0、CS → PA4、SCK → PA5、MISO → PA6、MOSI → PA7。
- OLED はソフトウェア I²C で接続します。SCL → PB8、SDA → PB9。書き込み用の `0x78` は 7 ビットアドレスの `0x3C` に相当します。
- ID が一致すると 8 MiB をスキャンします。`Used` は `0xFF` 以外のバイト数です。ファイルシステムの空き容量は分かりません。

> **`WRITE_DEMO = false` のまま使用してください。** 有効にすると、Winbond と判定された場合にアドレス 0 を含むセクターを消去して `RUST` を書き込みます。書き込みテストには予備のチップを使ってください。

## ビルド手順

rustup で Rust を導入し、リポジトリのルートで実行します。各プロジェクトは独立しており、`no_std`、`stm32f1xx-hal`、外部 8 MHz クロックを使用します。以下の操作ではビルドのみを行います。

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

2 つのディレクトリに `main1` があります。フラッシュ用のパッケージ名も `pwm_led` なので、作業ディレクトリと `--bin` を確認してください。書き込む前に各プロジェクトの `.cargo/config.toml` にある `E:/Rust/stm32-flash.ps1` を手元の設定に変更するか、書き込みツールで ELF を読み込んでください。このスクリプトはリポジトリに含まれていません。

## 今後の予定

1. **STM32C562** · NUCLEO-C562RE を使い、GPIO、クロック、シリアル通信から Rust の低レベルライブラリを作ります。
2. **ESP32-S3** · Rust の環境構築とデバッグの過程を記録し、STM32C562 と ESP32-S3 の双方向通信を実装します。
3. **Infineon TRAVEO 搭載のスマートカー** · C 側で起動とボードの初期化を行い、アプリのメインループを Rust に引き渡します。
4. **プリント基板** · 回路図、基板レイアウト、部品表、初回通電の記録を基板の版ごとに整理します。

[開発の各段階、確認項目、基板資料の一覧を見る →](ROADMAP.ja.md)

ドライバーの一部は AI を使って下書きする予定です。低レベルの変更はマニュアルと照合し、ビルド結果と実機での検証結果を分けて記録します。不具合の報告にはボードの型番、配線、コミット、実際の出力を添えてください。
