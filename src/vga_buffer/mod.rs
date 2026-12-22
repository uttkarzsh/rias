#[allow(dead_code)]
use volatile::Volatile;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Color {
    Black = 0,
    Blue = 1,
    Green = 2,
    Cyan = 3,
    Red = 4,
    Magenta = 5,
    Brown = 6,
    LightGray = 7,
    DarkGray = 8,
    LightBlue = 9,
    LightGreen = 10,
    LightCyan = 11,
    LightRed = 12,
    Pink = 13,
    Yellow = 14,
    White = 15,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct ColorCode(u8);

impl ColorCode {
    fn new(foreground: Color, background: Color) -> ColorCode {
        ColorCode((background as u8) << 4 | (foreground as u8))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
struct ScreenChar {
    ascii_character: u8,
    color_code: ColorCode,
}

pub const BUFFER_HEIGHT: usize = 25;
pub const BUFFER_WIDTH: usize = 80;

#[repr(transparent)]
struct Buffer {
    chars: [[Volatile<ScreenChar>; BUFFER_WIDTH]; BUFFER_HEIGHT],
}

pub struct Writer {
    column_position: usize,
    color_code: ColorCode,
    buffer: &'static mut Buffer,
}

use core::fmt;

impl fmt::Write for Writer {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.write_string(s);
        Ok(())
    }
}

impl Writer {
    pub fn write_byte(&mut self, byte: u8) {
        match byte {
            b'\n' => self.new_line(),
            0x08 => self.backspace(),
            byte => {
                if self.column_position >= BUFFER_WIDTH {
                    self.new_line();
                }

                let row = BUFFER_HEIGHT - 1;
                let col = self.column_position;

                let color_code = self.color_code;

                self.buffer.chars[row][col].write(ScreenChar {
                    ascii_character: byte,
                    color_code,
                });
                self.column_position += 1;
            }
        }
    }

    pub fn new_line(&mut self) {
        for row in 1..BUFFER_HEIGHT {
            for col in 0..BUFFER_WIDTH {
                let character = self.buffer.chars[row][col].read();
                self.buffer.chars[row - 1][col].write(character);
            }
        }

        self.clear_row(BUFFER_HEIGHT - 1);
        self.column_position = 0;
    }

    pub fn backspace(&mut self) {
        if self.column_position == 0 {
            return;
        }
        self.column_position -= 1;
        let blank = ScreenChar {
            ascii_character: b' ',
            color_code: self.color_code,
        };
        self.buffer.chars[BUFFER_HEIGHT - 1][self.column_position].write(blank);
    }

    pub fn clear_row(&mut self, row: usize) {
        let blank = ScreenChar {
            ascii_character: b' ',
            color_code: self.color_code,
        };

        for cell in self.buffer.chars[row].iter_mut() {
            cell.write(blank);
        }
    }

    pub fn clear_screen(&mut self) {
        for row in 0..BUFFER_HEIGHT {
            self.clear_row(row);
        }
        self.column_position = 0;
    }

    /// moves the blinking cursor to where the next character will go
    pub fn update_cursor(&self) {
        use x86_64::instructions::port::Port;

        let col = self.column_position.min(BUFFER_WIDTH - 1);
        let pos = ((BUFFER_HEIGHT - 1) * BUFFER_WIDTH + col) as u16;
        let mut index = Port::<u8>::new(0x3D4);
        let mut data = Port::<u8>::new(0x3D5);
        unsafe {
            index.write(0x0F);
            data.write(pos as u8);
            index.write(0x0E);
            data.write((pos >> 8) as u8);
        }
    }

    pub fn write_at(&mut self, row: usize, col: usize, s: &str, fg: Color, bg: Color) {
        if row >= BUFFER_HEIGHT {
            return;
        }
        let color_code = ColorCode::new(fg, bg);
        for (i, byte) in s.bytes().enumerate() {
            if col + i >= BUFFER_WIDTH {
                break;
            }
            let ascii_character = match byte {
                0x20..=0x7e => byte,
                _ => 0xfe,
            };
            self.buffer.chars[row][col + i].write(ScreenChar {
                ascii_character,
                color_code,
            });
        }
    }

    pub fn draw_glyphs(&mut self, row: usize, col: usize, width: usize, first: u8, attrs: &[u8]) {
        for (i, &attr) in attrs.iter().enumerate() {
            let (r, c) = (row + i / width, col + i % width);
            if r < BUFFER_HEIGHT && c < BUFFER_WIDTH {
                self.buffer.chars[r][c].write(ScreenChar {
                    ascii_character: first.wrapping_add(i as u8),
                    color_code: ColorCode(attr),
                });
            }
        }
    }

    pub fn set_cursor_visible(&self, visible: bool) {
        use x86_64::instructions::port::Port;

        let mut index = Port::<u8>::new(0x3D4);
        let mut data = Port::<u8>::new(0x3D5);
        unsafe {
            index.write(0x0A);
            let start = data.read();
            data.write(if visible { start & !0x20 } else { start | 0x20 });
        }
    }

    pub fn write_string(&mut self, s: &str) {
        for byte in s.bytes() {
            match byte {
                0x08 | 0x20..=0x7e | b'\n' => self.write_byte(byte),
                _ => self.write_byte(0xfe),
            }
        }
    }
}

use lazy_static::lazy_static;
use spin::Mutex;

lazy_static! {
    pub static ref WRITER: Mutex<Writer> = Mutex::new(Writer {
        column_position: 0,
        color_code: ColorCode::new(Color::Red, Color::Black),
        buffer: unsafe { &mut *(0xb8000 as *mut Buffer) },
    });
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => ($crate::vga_buffer::_print(format_args!($($arg)*)));
}

#[macro_export]
macro_rules! println {
    () => ($crate::print!("\n"));
    ($($arg:tt)*) => ($crate::print!("{}\n", format_args!($($arg)*)));
}

#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    use core::fmt::Write;
    use x86_64::instructions::interrupts;

    interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        writer.write_fmt(args).unwrap();
        writer.update_cursor();
    });
}

const DAC_INDEX: [u8; 16] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x14, 0x07, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F,
];

pub fn palette() -> [[u8; 3]; 16] {
    use x86_64::instructions::port::Port;

    let mut colors = [[0; 3]; 16];
    let mut index = Port::<u8>::new(0x3C7);
    let mut data = Port::<u8>::new(0x3C9);
    for (dac, rgb) in DAC_INDEX.iter().zip(colors.iter_mut()) {
        unsafe {
            index.write(*dac);
            for c in rgb.iter_mut() {
                *c = data.read();
            }
        }
    }
    colors
}

pub fn set_palette(colors: &[[u8; 3]; 16]) {
    for (dac, rgb) in DAC_INDEX.iter().zip(colors) {
        write_dac(*dac, *rgb);
    }
}

pub fn set_color_rgb(color: Color, rgb: [u8; 3]) {
    write_dac(DAC_INDEX[color as usize], rgb);
}

fn write_dac(dac: u8, rgb: [u8; 3]) {
    use x86_64::instructions::port::Port;

    let mut data = Port::<u8>::new(0x3C9);
    unsafe {
        Port::<u8>::new(0x3C8).write(dac);
        for c in rgb {
            data.write(c);
        }
    }
}

pub fn set_blink(enabled: bool) {
    use x86_64::instructions::port::Port;

    let mut attr = Port::<u8>::new(0x3C0);
    unsafe {
        Port::<u8>::new(0x3DA).read();
        attr.write(0x30);
        let mode: u8 = Port::<u8>::new(0x3C1).read();
        attr.write(if enabled { mode | 0x08 } else { mode & !0x08 });
    }
}

pub fn swap_glyphs(first: u8, glyphs: &mut [[u8; 16]]) {
    use x86_64::instructions::{interrupts, port::Port};

    assert!(first as usize + glyphs.len() <= 256);
    let font = crate::memory::phys_to_virt(0xA0000).as_mut_ptr::<u8>();
    let set = |index: u16, reg: u8, value: u8| unsafe {
        Port::<u8>::new(index).write(reg);
        Port::<u8>::new(index + 1).write(value);
    };
    interrupts::without_interrupts(|| {
        set(0x3C4, 0x02, 0x04);
        set(0x3C4, 0x04, 0x07);
        set(0x3CE, 0x04, 0x02);
        set(0x3CE, 0x05, 0x00);
        set(0x3CE, 0x06, 0x00);
        for (i, glyph) in glyphs.iter_mut().enumerate() {
            for (row, byte) in glyph.iter_mut().enumerate() {
                unsafe {
                    let cell = font.add((first as usize + i) * 32 + row);
                    let old = cell.read_volatile();
                    cell.write_volatile(*byte);
                    *byte = old;
                }
            }
        }
        set(0x3C4, 0x02, 0x03);
        set(0x3C4, 0x04, 0x03);
        set(0x3CE, 0x04, 0x00);
        set(0x3CE, 0x05, 0x10);
        set(0x3CE, 0x06, 0x0E);
    });
}

pub fn set_nine_dot(enabled: bool) {
    use x86_64::instructions::port::Port;

    let mut seq_index = Port::<u8>::new(0x3C4);
    let mut seq_data = Port::<u8>::new(0x3C5);
    let mut attr = Port::<u8>::new(0x3C0);
    unsafe {
        seq_index.write(0x01);
        let clocking: u8 = seq_data.read();
        seq_data.write(if enabled {
            clocking & !0x01
        } else {
            clocking | 0x01
        });
        Port::<u8>::new(0x3DA).read();
        attr.write(0x33);
        attr.write(if enabled { 0x08 } else { 0x00 });
    }
}

/// runs f with foreground colour fg, then restores the old colour
pub fn with_color<R>(fg: Color, f: impl FnOnce() -> R) -> R {
    use x86_64::instructions::interrupts;

    let old = interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        let old = writer.color_code;
        writer.color_code = ColorCode::new(fg, Color::Black);
        old
    });
    let result = f();
    interrupts::without_interrupts(|| WRITER.lock().color_code = old);
    result
}

#[test_case]
fn test_println_simple() {
    println!("test simple print");
}

#[test_case]
fn test_println_many() {
    for _ in 0..10 {
        println!("test multi print");
    }
}

#[test_case]
fn test_println_output() {
    use core::fmt::Write;
    use x86_64::instructions::interrupts;

    let s = "Some test string. Messi is the goat";
    interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        writeln!(writer, "\n{}", s).expect("writeln failed nooooo");

        for (i, c) in s.chars().enumerate() {
            let screen_char = writer.buffer.chars[BUFFER_HEIGHT - 2][i].read();
            assert_eq!(char::from(screen_char.ascii_character), c);
        }
    });
}
