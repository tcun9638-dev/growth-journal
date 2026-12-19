//! 平时写程序改这里即可。NUCLEO-C562RE 的 LD1 是 PA5，蓝色 B1 是 PC13。
use c562::Board;

pub fn run(b: Board) -> ! {
    let mut led = b.pa5.led();
    let mut key = b.pc13.button();

    // 开机闪两次确认程序已运行，然后每按一次 B1 切换一次灯。
    for _ in 0..2 {
        led.on();
        b.time.delay_ms(200);
        led.off();
        b.time.delay_ms(200);
    }
    loop {
        if key.pressed() {
            led.toggle();
        }
        b.time.delay_ms(1);
    }
}
