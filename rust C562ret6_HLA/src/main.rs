#![no_std]
#![no_main]

mod app;
use cortex_m_rt::entry;
use panic_halt as _;

#[entry]
fn main() -> ! {
    let board = c562::init().unwrap();
    app::run(board)
}
