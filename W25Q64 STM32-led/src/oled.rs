//! 0.96 寸 4 针 OLED（SSD1306 芯片，128x64 像素，I2C 接口）驱动。
//!
//! 接线：GND-GND，VCC-3.3V，SCL-PB8，SDA-PB9（想换引脚，改 main.rs 里那两行即可）。
//! 用“软件 I2C”：直接拨 GPIO 高低电平模拟时序，不依赖额外的库，任意引脚都能用。
//!
//! 用法：先在显存（RAM 里的 1KB 数组）里画，再调用 `refresh()` 一次性发到屏幕上。
//!   oled.clear();
//!   oled.show_string(0, 0, "Hello", 1);
//!   oled.refresh();
//!
//! 【Rust 小知识】
//! - `//!` 开头的注释是“模块文档注释”，写在文件开头，描述整个文件。
//! - `///` 开头的注释是“文档注释”，写在函数/结构体上面，鼠标悬停时 VS Code 会显示它。
//! - `//` 是普通注释，和 C 语言一样。
//! - 这个文件在 Rust 里叫一个“模块”（module），main.rs 里写 `mod oled;` 就能用它。

// `use` 相当于 C 语言的 #include + 起个短名字。
// 写了 `use cortex_m::asm;` 以后，就可以用 `asm::delay(...)`，不用写全名 `cortex_m::asm::delay(...)`。
use cortex_m::asm;
// 花括号 {} 表示一次引入多个东西：
//   PB8、PB9   = 代表“PB8 引脚”“PB9 引脚”的类型
//   Output     = 输出模式
//   OpenDrain  = 开漏
use stm32f1xx_hal::gpio::{OpenDrain, Output, PB8, PB9};

// `const` 定义常量，相当于 C 的 #define，但有类型（u8 = 无符号 8 位整数，即 C 的 uint8_t）。
// Rust 常量名习惯全大写。
/// OLED 的 I2C 地址（写）：0x78（7 位地址 0x3C 左移一位）。少数模块是 0x7A。
const OLED_ADDR: u8 = 0x78;

// `pub` = public（公开），别的文件（main.rs）也能用。不写 pub 就只能在本文件里用。
// `usize` 是“和 CPU 位数一样宽的无符号整数”，STM32 上是 32 位。
// Rust 规定：数组下标必须是 usize 类型，所以跟坐标/下标有关的都用 usize。
pub const WIDTH: usize = 128; // 屏幕宽 128 像素
pub const HEIGHT: usize = 64; // 屏幕高 64 像素

// ═══════════════════════════════════════════════════════════════
// 结构体：把 OLED 需要的东西打包在一起（相当于 C 的 struct）
// ═══════════════════════════════════════════════════════════════
pub struct Oled {
    // 字段写法是 `名字: 类型`（和 C 相反，C 是 `类型 名字`）。
    //
    // `PB8<Output<OpenDrain>>` 读作：“PB8 引脚，处于 输出-开漏 模式”。
    // 尖括号 <> 是“泛型参数”，可以理解为类型的附加说明。
    // 好处：引脚模式写在类型里，编译器会检查。比如你给一个“输入模式”的引脚
    // 调用 set_high()，直接编译报错，而不是等到烧进去才发现不对。
    scl: PB8<Output<OpenDrain>>,
    sda: PB9<Output<OpenDrain>>,

    // 显存：二维数组。Rust 数组写法是 `[元素类型; 个数]`。
    // `[[u8; 128]; 8]` = 8 行，每行 128 个 u8，共 1024 字节。
    // 屏幕 64 行像素分成 8 “页”，每页 8 行像素；一个字节竖着管 8 个像素（低位在上）。
    buf: [[u8; WIDTH]; HEIGHT / 8],
}

// `impl 结构体名 { ... }` 里面写这个结构体的“方法”（属于它的函数）。
// 相当于 C++ 的类成员函数。
impl Oled {
    // ───────────── 创建 ─────────────

    /// 创建并初始化 OLED。
    ///
    /// 【Rust 小知识】
    /// - `fn 名字(参数: 类型) -> 返回类型` 定义函数。
    /// - `Self` 就是“当前这个类型”，这里等于 `Oled`。
    /// - 这个函数没有 `self` 参数，所以用 `Oled::new(...)` 调用（类似 C++ 静态函数/构造函数）。
    /// - 参数 scl、sda 传进来以后，“所有权”就转移给了 Oled。
    ///   之后 main 里不能再直接用这两个引脚了——编译器保证不会有两处代码同时乱动同一个引脚。
    pub fn new(scl: PB8<Output<OpenDrain>>, sda: PB9<Output<OpenDrain>>) -> Self {
        // `let` 定义变量。Rust 变量默认“不可修改”，要改就必须加 `mut`（mutable，可变的）。
        let mut oled = Oled {
            scl, // 字段名和变量名一样时可以简写，等价于 `scl: scl`
            sda,
            buf: [[0; WIDTH]; HEIGHT / 8], // `[0; 128]` = 128 个 0
        };

        // 空闲时 I2C 两根线都是高电平
        oled.scl.set_high();
        oled.sda.set_high();

        // 空转一定数量的 CPU 周期来延时。72MHz 下 72_000 个周期 ≈ 1ms，乘 100 ≈ 100ms。
        // 数字里的下划线 `_` 只是为了好看，`72_000` 就是 `72000`。
        asm::delay(72_000 * 100); // 上电等约 100ms，让屏幕稳定

        oled.init();

        // 函数最后一行“不加分号”，就表示把这个值返回出去（等价于 `return oled;`）。
        oled
    }

    // ───────────── 软件 I2C 底层 ─────────────
    //
    // I2C 只有两根线：SCL（时钟）和 SDA（数据）。
    // 规则：SCL 为低时可以改 SDA；SCL 为高时 SDA 必须稳定（对方此时读数据）。
    // 例外：SCL 为高时 SDA 变化，表示“起始”或“停止”信号。

    /// 短暂等待，让信号稳定。
    /// `#[inline(always)]` 是“属性”，告诉编译器把这个函数直接展开到调用处，省掉函数调用开销。
    #[inline(always)]
    fn i2c_delay() {
        asm::delay(10); // 等 10 个 CPU 周期，I2C 速度大约几百 kHz，SSD1306 完全吃得消
    }

    /// 起始信号：SCL 高电平期间，SDA 从高变低。
    ///
    /// 【Rust 小知识】`&mut self` 表示“借用自己，并且要修改自己”。
    /// 因为拨引脚电平会改变引脚状态，所以要 `mut`。
    /// 调用时写 `self.i2c_start()` 或 `oled.i2c_start()`，self 会自动传进来。
    fn i2c_start(&mut self) {
        self.sda.set_high();
        self.scl.set_high();
        Self::i2c_delay(); // 没有 self 参数的函数要用 `Self::函数名()` 调用
        self.sda.set_low(); // SCL 高时 SDA 拉低 = 起始信号
        Self::i2c_delay();
        self.scl.set_low(); // 拉低时钟，准备发数据
    }

    /// 停止信号：SCL 高电平期间，SDA 从低变高。
    fn i2c_stop(&mut self) {
        self.sda.set_low();
        self.scl.set_high();
        Self::i2c_delay();
        self.sda.set_high(); // SCL 高时 SDA 拉高 = 停止信号
        Self::i2c_delay();
    }

    /// 发送一个字节（8 位），高位先发。
    fn i2c_send_byte(&mut self, byte: u8) {
        // `for i in 0..8` 让 i 依次等于 0,1,2,...,7（注意：不包含 8）。
        // 相当于 C 的 `for (int i = 0; i < 8; i++)`。
        for i in 0..8 {
            // `0x80 >> i` 依次是 0x80,0x40,...,0x01，用来取出第 7 位、第 6 位……第 0 位。
            // Rust 的 if 条件必须是 bool 类型，不能像 C 一样直接写 `if (byte & 0x80)`，
            // 所以要写 `!= 0` 把它变成 true/false。条件也不需要加小括号。
            if byte & (0x80 >> i) != 0 {
                self.sda.set_high(); // 这一位是 1
            } else {
                self.sda.set_low(); // 这一位是 0
            }
            Self::i2c_delay();
            self.scl.set_high(); // 时钟拉高：对方在这时读取 SDA
            Self::i2c_delay();
            self.scl.set_low(); // 时钟拉低：准备下一位
        }

        // 第 9 个时钟是从机应答（ACK）。我们只往屏幕写、不读，这里不检查应答，
        // 松开 SDA，给一个时钟脉冲跳过即可。
        self.sda.set_high();
        Self::i2c_delay();
        self.scl.set_high();
        Self::i2c_delay();
        self.scl.set_low();
    }

    /// 给 OLED 写一条命令（比如“开显示”“设置亮度”）。
    /// 一次 I2C 通信的格式：起始 → 地址 → 控制字节 → 命令 → 停止
    fn write_cmd(&mut self, cmd: u8) {
        self.i2c_start();
        self.i2c_send_byte(OLED_ADDR);
        self.i2c_send_byte(0x00); // 控制字节 0x00 = 后面跟的是“命令”
        self.i2c_send_byte(cmd);
        self.i2c_stop();
    }

    /// 连续写一串显示数据（就是要显示的像素）。
    ///
    /// 【Rust 小知识】`&[u8]` 叫“切片”，表示“一段连续的 u8，长度不固定”。
    /// 相当于 C 里的“指针 + 长度”两个参数，但 Rust 把长度打包在一起了，不会越界。
    fn write_data(&mut self, data: &[u8]) {
        self.i2c_start();
        self.i2c_send_byte(OLED_ADDR);
        self.i2c_send_byte(0x40); // 控制字节 0x40 = 后面跟的是“显示数据”
        // `for &d in data` 依次取出切片里的每个字节。
        // 前面的 `&` 是“解引用”：遍历得到的是 &u8（引用），加 & 后 d 就是 u8 本身。
        for &d in data {
            self.i2c_send_byte(d);
        }
        self.i2c_stop();
    }

    // ───────────── 初始化 ─────────────

    /// 发送一串初始化命令，让 SSD1306 进入正常工作状态。
    /// 这些命令来自 SSD1306 数据手册，基本是固定写法，照抄即可。
    fn init(&mut self) {
        // 常量数组：类型是 `[u8; 22]`，22 个字节。个数必须写对，写错编译器会报错提醒你。
        const INIT_CMDS: [u8; 22] = [
            0xAE, // 关显示（配置期间先关掉）
            0xD5, 0x80, // 时钟分频
            0xA8, 0x3F, // 多路复用率 = 64 行
            0xD3, 0x00, // 显示偏移 = 0
            0x40, // 起始行 = 0
            0xA1, // 左右方向（改成 0xA0 则左右翻转）
            0xC8, // 上下方向（改成 0xC0 则上下翻转）
            0xDA, 0x12, // COM 引脚配置
            0x81, 0xCF, // 对比度（亮度），0x00~0xFF，越大越亮
            0xD9, 0xF1, // 预充电周期
            0xDB, 0x30, // VCOMH 电压
            0xA4, // 按显存内容显示
            0xA6, // 正常显示（改成 0xA7 = 反色：黑字白底）
            0x8D, 0x14, // 开电荷泵（必须，不然屏幕不亮！）
        ];

        // `.iter()` 生成一个“迭代器”，可以逐个取出数组元素。
        for &c in INIT_CMDS.iter() {
            self.write_cmd(c);
        }

        self.write_cmd(0xAF); // 开显示
        self.clear(); // 清空显存
        self.refresh(); // 把空白的显存发过去，清掉屏幕上上电时的雪花点
    }

    // ───────────── 显存操作 ─────────────

    /// 把显存整个发到屏幕上（画完东西一定要调用它才看得到！）
    pub fn refresh(&mut self) {
        // 8 页，一页一页发
        for page in 0..HEIGHT / 8 {
            // `page as u8`：把 usize 类型转换成 u8。
            // Rust 不会自动转换整数类型（C 会偷偷转），必须用 `as` 明确写出来，避免隐藏 bug。
            self.write_cmd(0xB0 + page as u8); // 设置页地址：0xB0~0xB7
            self.write_cmd(0x00); // 列地址低 4 位 = 0
            self.write_cmd(0x10); // 列地址高 4 位 = 0   → 从第 0 列开始

            // 先把这一页的 128 字节复制出来。
            // 为什么要复制？因为 `self.write_data(...)` 要“可变借用” self，
            // 而 `&self.buf[page]` 又在“借用” self 的一部分，Rust 不允许同时这样借（防止数据被意外改掉）。
            // 复制一份 128 字节到栈上，问题就解决了，代价很小。
            let row = self.buf[page];
            self.write_data(&row); // `&row`：把数组借出去，自动变成切片 &[u8]
        }
    }

    /// 清空显存（只改 RAM，要 refresh() 后屏幕才会变）
    pub fn clear(&mut self) {
        self.buf = [[0; WIDTH]; HEIGHT / 8];
    }

    /// 画一个点。
    /// - x：横坐标 0~127（从左往右）
    /// - y：纵坐标 0~63（从上往下）
    /// - on：true 点亮 / false 熄灭（Rust 的布尔类型叫 bool，值是 true/false）
    pub fn set_pixel(&mut self, x: usize, y: usize, on: bool) {
        if x >= WIDTH || y >= HEIGHT {
            return; // 超出屏幕就不画（不然数组越界，Rust 会直接 panic 停机）
        }
        // y / 8 = 在第几页；y % 8 = 在这一页的第几位
        if on {
            self.buf[y / 8][x] |= 1 << (y % 8); // 把那一位置 1
        } else {
            self.buf[y / 8][x] &= !(1 << (y % 8)); // 把那一位清 0（Rust 的按位取反是 `!`，不是 C 的 `~`）
        }
    }

    /// 显示一个字符，左上角在 (x, y) 像素处。
    /// - scale = 1：6x8 小字（一行能放 21 个字，共 8 行）
    /// - scale = 2：12x16 大字（一行能放 10 个字，共 4 行）
    ///
    /// 【Rust 小知识】`char` 是 Rust 的字符类型，和 C 不同，它占 4 字节，能装中文等任何 Unicode 字符。
    /// 但我们的字库只有英文，所以先转成数字判断范围。
    pub fn show_char(&mut self, x: usize, y: usize, ch: char, scale: usize) {
        let c = ch as usize; // 字符 → 编码数字，比如 'A' → 65

        // Rust 的 if 是“表达式”，可以有返回值，直接赋给变量（类似 C 的三目运算符 ? :）。
        // `(0x20..=0x7E)` 是一个范围，`..=` 表示包含结尾；`.contains(&c)` 判断 c 在不在范围内。
        // 字库从空格（0x20）开始，所以下标要减 0x20。不认识的字符就显示 '?'。
        // `b'?'` 是“字节字面量”，类型是 u8，值是 '?' 的 ASCII 码 63。
        let idx = if (0x20..=0x7E).contains(&c) {
            c - 0x20
        } else {
            b'?' as usize - 0x20
        };

        // `&FONT_5X8[idx]`：借用字库里这个字的 5 个字节，不复制
        let glyph = &FONT_5X8[idx];

        // 一个字占 6 列：5 列字形 + 1 列空白（字和字之间留空）
        for col in 0..6 {
            let bits = if col < 5 { glyph[col] } else { 0 };
            // 每列 8 个像素，逐个画
            for row in 0..8 {
                let on = bits & (1 << row) != 0; // 这一位是 1 就点亮
                // 放大：每个点画成 scale × scale 的小方块
                for dx in 0..scale {
                    for dy in 0..scale {
                        self.set_pixel(x + col * scale + dx, y + row * scale + dy, on);
                    }
                }
            }
        }
    }

    /// 显示字符串（只支持英文、数字和常见符号）
    ///
    /// 【Rust 小知识】`&str` 是“字符串切片”，代码里写的 "Hello" 就是这个类型。
    /// - `s.chars()` 把字符串拆成一个个字符
    /// - `.enumerate()` 顺便给每个字符编号，得到 (序号, 字符)
    /// - `for (i, ch) in ...` 一次拿到这两个值（这种写法叫“解构”）
    pub fn show_string(&mut self, x: usize, y: usize, s: &str, scale: usize) {
        for (i, ch) in s.chars().enumerate() {
            // 第 i 个字符的横坐标 = 起点 + i × 字宽（6 像素 × 放大倍数）
            self.show_char(x + i * 6 * scale, y, ch, scale);
        }
    }

    /// 显示无符号整数。len = 显示几位（不足前面补 0，比如 len=5 时 42 显示为 00042）
    ///
    /// 参数前面加 `mut`（`mut num`）表示函数里要修改这个参数。
    pub fn show_num(&mut self, x: usize, y: usize, mut num: u32, len: usize, scale: usize) {
        // `(0..len).rev()` = 倒着数：len-1, ..., 1, 0。
        // 因为 num % 10 先拿到的是个位，个位要放在最右边。
        for i in (0..len).rev() {
            let digit = (num % 10) as u8; // 取出最低位数字 0~9
            num /= 10; // 去掉最低位
            // b'0' + digit 就是这个数字的 ASCII 码，再 `as char` 转成字符
            self.show_char(x + i * 6 * scale, y, (b'0' + digit) as char, scale);
        }
    }

    /// 显示带符号整数，前面带 +/- 号，len = 数字位数（不含符号）
    ///
    /// i32 = 有符号 32 位整数（C 的 int32_t）
    pub fn show_signed_num(&mut self, x: usize, y: usize, num: i32, len: usize, scale: usize) {
        self.show_char(x, y, if num < 0 { '-' } else { '+' }, scale);
        // `.unsigned_abs()` 取绝对值并转成 u32（直接 abs 遇到 i32 最小值会溢出，这个更安全）
        self.show_num(x + 6 * scale, y, num.unsigned_abs(), len, scale);
    }

    /// 显示十六进制数，len = 显示几位（比如 len=4 时 255 显示为 00FF）
    pub fn show_hex(&mut self, x: usize, y: usize, mut num: u32, len: usize, scale: usize) {
        for i in (0..len).rev() {
            let d = (num & 0xF) as u8; // 取最低 4 位，0~15
            num >>= 4; // 右移 4 位，准备取下一位
            let ch = if d < 10 { b'0' + d } else { b'A' + d - 10 }; // 0~9 → '0'~'9'，10~15 → 'A'~'F'
            self.show_char(x + i * 6 * scale, y, ch as char, scale);
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// 字库
// ═══════════════════════════════════════════════════════════════

/// 5x8 ASCII 字库（从 0x20 空格 到 0x7E ~，共 95 个字符）。
/// 每个字 5 列，每列一个字节，低位在上、高位在下。
///
/// 例如 'A' = [0x7E, 0x11, 0x11, 0x11, 0x7E]，把每个字节竖着画出来（1 = 亮）：
/// ```text
///   列: 0 1 2 3 4
/// 位0:  . # # # .
/// 位1:  # . . . #
/// 位2:  # . . . #
/// 位3:  # . . . #
/// 位4:  # # # # #
/// 位5:  # . . . #
/// 位6:  # . . . #
/// 位7:  . . . . .
/// ```
/// 数组类型 `[[u8; 5]; 95]` = 95 个字，每个字 5 个字节。
/// `const` 数据会放在 Flash 里，不占 RAM。
const FONT_5X8: [[u8; 5]; 95] = [
    [0x00, 0x00, 0x00, 0x00, 0x00], // ' '
    [0x00, 0x00, 0x5F, 0x00, 0x00], // !
    [0x00, 0x07, 0x00, 0x07, 0x00], // "
    [0x14, 0x7F, 0x14, 0x7F, 0x14], // #
    [0x24, 0x2A, 0x7F, 0x2A, 0x12], // $
    [0x23, 0x13, 0x08, 0x64, 0x62], // %
    [0x36, 0x49, 0x55, 0x22, 0x50], // &
    [0x00, 0x05, 0x03, 0x00, 0x00], // '
    [0x00, 0x1C, 0x22, 0x41, 0x00], // (
    [0x00, 0x41, 0x22, 0x1C, 0x00], // )
    [0x08, 0x2A, 0x1C, 0x2A, 0x08], // *
    [0x08, 0x08, 0x3E, 0x08, 0x08], // +
    [0x00, 0x50, 0x30, 0x00, 0x00], // ,
    [0x08, 0x08, 0x08, 0x08, 0x08], // -
    [0x00, 0x60, 0x60, 0x00, 0x00], // .
    [0x20, 0x10, 0x08, 0x04, 0x02], // /
    [0x3E, 0x51, 0x49, 0x45, 0x3E], // 0
    [0x00, 0x42, 0x7F, 0x40, 0x00], // 1
    [0x42, 0x61, 0x51, 0x49, 0x46], // 2
    [0x21, 0x41, 0x45, 0x4B, 0x31], // 3
    [0x18, 0x14, 0x12, 0x7F, 0x10], // 4
    [0x27, 0x45, 0x45, 0x45, 0x39], // 5
    [0x3C, 0x4A, 0x49, 0x49, 0x30], // 6
    [0x01, 0x71, 0x09, 0x05, 0x03], // 7
    [0x36, 0x49, 0x49, 0x49, 0x36], // 8
    [0x06, 0x49, 0x49, 0x29, 0x1E], // 9
    [0x00, 0x36, 0x36, 0x00, 0x00], // :
    [0x00, 0x56, 0x36, 0x00, 0x00], // ;
    [0x08, 0x14, 0x22, 0x41, 0x00], // <
    [0x14, 0x14, 0x14, 0x14, 0x14], // =
    [0x00, 0x41, 0x22, 0x14, 0x08], // >
    [0x02, 0x01, 0x51, 0x09, 0x06], // ?
    [0x32, 0x49, 0x79, 0x41, 0x3E], // @
    [0x7E, 0x11, 0x11, 0x11, 0x7E], // A
    [0x7F, 0x49, 0x49, 0x49, 0x36], // B
    [0x3E, 0x41, 0x41, 0x41, 0x22], // C
    [0x7F, 0x41, 0x41, 0x22, 0x1C], // D
    [0x7F, 0x49, 0x49, 0x49, 0x41], // E
    [0x7F, 0x09, 0x09, 0x09, 0x01], // F
    [0x3E, 0x41, 0x49, 0x49, 0x7A], // G
    [0x7F, 0x08, 0x08, 0x08, 0x7F], // H
    [0x00, 0x41, 0x7F, 0x41, 0x00], // I
    [0x20, 0x40, 0x41, 0x3F, 0x01], // J
    [0x7F, 0x08, 0x14, 0x22, 0x41], // K
    [0x7F, 0x40, 0x40, 0x40, 0x40], // L
    [0x7F, 0x02, 0x0C, 0x02, 0x7F], // M
    [0x7F, 0x04, 0x08, 0x10, 0x7F], // N
    [0x3E, 0x41, 0x41, 0x41, 0x3E], // O
    [0x7F, 0x09, 0x09, 0x09, 0x06], // P
    [0x3E, 0x41, 0x51, 0x21, 0x5E], // Q
    [0x7F, 0x09, 0x19, 0x29, 0x46], // R
    [0x46, 0x49, 0x49, 0x49, 0x31], // S
    [0x01, 0x01, 0x7F, 0x01, 0x01], // T
    [0x3F, 0x40, 0x40, 0x40, 0x3F], // U
    [0x1F, 0x20, 0x40, 0x20, 0x1F], // V
    [0x3F, 0x40, 0x38, 0x40, 0x3F], // W
    [0x63, 0x14, 0x08, 0x14, 0x63], // X
    [0x07, 0x08, 0x70, 0x08, 0x07], // Y
    [0x61, 0x51, 0x49, 0x45, 0x43], // Z
    [0x00, 0x7F, 0x41, 0x41, 0x00], // [
    [0x02, 0x04, 0x08, 0x10, 0x20], // \
    [0x00, 0x41, 0x41, 0x7F, 0x00], // ]
    [0x04, 0x02, 0x01, 0x02, 0x04], // ^
    [0x40, 0x40, 0x40, 0x40, 0x40], // _
    [0x00, 0x01, 0x02, 0x04, 0x00], // `
    [0x20, 0x54, 0x54, 0x54, 0x78], // a
    [0x7F, 0x48, 0x44, 0x44, 0x38], // b
    [0x38, 0x44, 0x44, 0x44, 0x20], // c
    [0x38, 0x44, 0x44, 0x48, 0x7F], // d
    [0x38, 0x54, 0x54, 0x54, 0x18], // e
    [0x08, 0x7E, 0x09, 0x01, 0x02], // f
    [0x0C, 0x52, 0x52, 0x52, 0x3E], // g
    [0x7F, 0x08, 0x04, 0x04, 0x78], // h
    [0x00, 0x44, 0x7D, 0x40, 0x00], // i
    [0x20, 0x40, 0x44, 0x3D, 0x00], // j
    [0x7F, 0x10, 0x28, 0x44, 0x00], // k
    [0x00, 0x41, 0x7F, 0x40, 0x00], // l
    [0x7C, 0x04, 0x18, 0x04, 0x78], // m
    [0x7C, 0x08, 0x04, 0x04, 0x78], // n
    [0x38, 0x44, 0x44, 0x44, 0x38], // o
    [0x7C, 0x14, 0x14, 0x14, 0x08], // p
    [0x08, 0x14, 0x14, 0x18, 0x7C], // q
    [0x7C, 0x08, 0x04, 0x04, 0x08], // r
    [0x48, 0x54, 0x54, 0x54, 0x20], // s
    [0x04, 0x3F, 0x44, 0x40, 0x20], // t
    [0x3C, 0x40, 0x40, 0x20, 0x7C], // u
    [0x1C, 0x20, 0x40, 0x20, 0x1C], // v
    [0x3C, 0x40, 0x30, 0x40, 0x3C], // w
    [0x44, 0x28, 0x10, 0x28, 0x44], // x
    [0x0C, 0x50, 0x50, 0x50, 0x3C], // y
    [0x44, 0x64, 0x54, 0x4C, 0x44], // z
    [0x00, 0x08, 0x36, 0x41, 0x00], // {
    [0x00, 0x00, 0x7F, 0x00, 0x00], // |
    [0x00, 0x41, 0x36, 0x08, 0x00], // }
    [0x08, 0x04, 0x08, 0x10, 0x08], // ~
];
