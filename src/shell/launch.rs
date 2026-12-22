use super::splash;
use crate::{
    println,
    task::keyboard::KeyReader,
    vga_buffer::{self, BUFFER_WIDTH, Color, WRITER},
};
use pc_keyboard::{DecodedKey, KeyCode};
use x86_64::instructions::interrupts;

const LOGO: [&str; 5] = [
    "      _            ___  ____",
    " _ __(_) __ _ ___ / _ \\/ ___|",
    "| '__| |/ _` / __| | | \\___ \\",
    "| |  | | (_| \\__ \\ |_| |___) |",
    "|_|  |_|\\__,_|___/\\___/|____/",
];
const TAGLINE: &str = "crimson kerneled edition";
const LOGIN: &str = "[  login  ]";
const EXIT: &str = "[  exit   ]";
const GAP: usize = 6;

const IMAGE_ROW: usize = 2;
const LOGO_ROW: usize = 12;
const TAGLINE_ROW: usize = 17;
const BUTTON_ROW: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Login,
    Exit,
}

impl Choice {
    fn toggle(self) -> Self {
        match self {
            Choice::Login => Choice::Exit,
            Choice::Exit => Choice::Login,
        }
    }
}

pub async fn show(keys: &mut KeyReader) -> Choice {
    let saved = vga_buffer::palette();
    for (color, rgb) in splash::PALETTE {
        vga_buffer::set_color_rgb(color, rgb);
    }
    vga_buffer::set_blink(false);
    vga_buffer::set_nine_dot(false);
    let mut font = splash::GLYPHS;
    vga_buffer::swap_glyphs(splash::FIRST_GLYPH, &mut font);
    let mut selected = Choice::Login;
    draw_screen();
    draw_buttons(selected);
    loop {
        match keys.next_key().await {
            DecodedKey::RawKey(KeyCode::ArrowLeft | KeyCode::ArrowRight)
            | DecodedKey::Unicode('\t') => {
                selected = selected.toggle();
                draw_buttons(selected);
            }
            DecodedKey::Unicode('\n') => {
                restore(&saved, &mut font);
                return selected;
            }
            _ => {}
        }
    }
}

fn restore(saved: &[[u8; 3]; 16], font: &mut [[u8; 16]]) {
    interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        writer.clear_screen();
        writer.set_cursor_visible(true);
    });
    vga_buffer::swap_glyphs(splash::FIRST_GLYPH, font);
    vga_buffer::set_palette(saved);
    vga_buffer::set_blink(true);
    vga_buffer::set_nine_dot(true);
}

pub fn welcome() {
    println!(" Welcome! You are logged in. This is the Crimson-Kerneled OS.");
    println!(" Enter \"help\" to start.");
    println!();
    println!();
}

fn centre(width: usize) -> usize {
    BUFFER_WIDTH.saturating_sub(width) / 2
}

fn draw_screen() {
    let logo_width = LOGO.iter().map(|line| line.len()).max().unwrap_or(0);
    let logo_col = centre(logo_width);
    interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        writer.clear_screen();
        writer.set_cursor_visible(false);
        writer.draw_glyphs(
            IMAGE_ROW,
            centre(splash::WIDTH),
            splash::WIDTH,
            splash::FIRST_GLYPH,
            &splash::ATTRS,
        );
        for (i, line) in LOGO.iter().enumerate() {
            writer.write_at(LOGO_ROW + i, logo_col, line, Color::Red, Color::Black);
        }
        writer.write_at(
            TAGLINE_ROW,
            logo_col + logo_width - TAGLINE.len(),
            TAGLINE,
            Color::Red,
            Color::Black,
        );
    });
}

fn draw_buttons(selected: Choice) {
    let start = centre(LOGIN.len() + GAP + EXIT.len());
    let style = |choice: Choice| {
        if choice == selected {
            (Color::White, Color::Red)
        } else {
            (Color::LightRed, Color::Black)
        }
    };
    interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        let (fg, bg) = style(Choice::Login);
        writer.write_at(BUTTON_ROW, start, LOGIN, fg, bg);
        let (fg, bg) = style(Choice::Exit);
        writer.write_at(BUTTON_ROW, start + LOGIN.len() + GAP, EXIT, fg, bg);
    });
}
