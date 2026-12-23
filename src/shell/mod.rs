pub mod commands;
pub mod fs_commands;
mod launch;
mod line;
mod splash;

use crate::{
    fs::{FILESYS, InodeId, ROOT, path::path_of},
    print, println,
    shell::line::Action,
    task::keyboard::KeyReader,
    vga_buffer::{BUFFER_WIDTH, Color, with_color},
};
use alloc::{format, string::String};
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
    line.set_limit(BUFFER_WIDTH - prompt(cwd));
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
                line.set_limit(BUFFER_WIDTH - prompt(cwd));
            }
            Action::Nothing => {}
        }
    }
}

/// returns the width of the prompt
fn prompt(cwd: InodeId) -> usize {
    let mut path = path_of(&mut *FILESYS.lock(), cwd).unwrap_or(String::from("?"));
    if path.len() > 40 {
        path = format!("..{}", &path[path.rfind('/').unwrap_or(0)..]);
    }
    let prompt = format!("riash:{path} > ");
    print!("{prompt}");
    prompt.len()
}
