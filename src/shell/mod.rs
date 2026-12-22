pub mod commands;
pub mod fs_commands;
mod launch;
mod line;
mod splash;

use crate::{
    fs::{InodeId, ROOT},
    print, println,
    shell::line::Action,
    task::keyboard::KeyReader,
    vga_buffer::{Color, with_color},
};
use launch::Choice;
use line::LineEditor;
use pc_keyboard::DecodedKey;

pub async fn run() {
    let mut keys = KeyReader::new();
    if launch::show(&mut keys).await == Choice::Exit {
        crate::shutdown();
    }
    launch::welcome();
    let mut line = LineEditor::new();
    let mut cwd: InodeId = ROOT;
    print!("riash > ");
    loop {
        let DecodedKey::Unicode(c) = keys.next_key().await else {
            continue;
        };
        match line.feed(c) {
            Action::Echo(c) => with_color(Color::Cyan, || print!("{c}")),
            Action::Erase => print!("\x08"),
            Action::Submit => {
                println!();
                with_color(Color::LightRed, || commands::execute(line.line(), &mut cwd));
                line.clear();
                print!("riash > ");
            }
            Action::Nothing => {}
        }
    }
}
