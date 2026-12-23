use super::fs_commands::{self, report, rest_of_line};
use crate::{print, println, shell::InodeId};

const COMMANDS: &[(&str, &str)] = &[
    ("help", "print this list"),
    ("echo", "print arguments"),
    ("clear", "clear the screen"),
    ("uptime", "show uptime"),
    ("meminfo", "show heap usage"),
    ("reboot", "reboot"),
    ("riasfetch", "show system stats"),
    ("ls [path]", "list a directory"),
    ("cd [path]", "change directory (no path: /)"),
    ("pwd", "print the current directory"),
    ("mkdir <path>", "create a directory"),
    ("touch <path>", "create an empty file"),
    ("cat <path>", "print a file"),
    ("write <path> <text>", "replace a file's contents"),
    ("append <path> <text>", "add a line to a file"),
    ("rm <path>", "remove a file"),
    ("rmdir <path>", "remove an empty directory"),
    ("exit | shutdown", "shutdown and exit rias"),
];

fn uptime() -> (u64, u64, u64) {
    let ticks = crate::interrupts::ticks();
    let secs = ticks * 65536 / 1_193_182;
    (secs / 3600, (secs / 60) % 60, secs % 60)
}

fn heap_usage() -> (usize, usize, usize) {
    let (used, free) = crate::allocator::heap_stats();
    let total = crate::allocator::HEAP_SIZE;
    (used / 1024, free / 1024, total / 1024)
}
pub fn execute(line: &str, cwd: &mut InodeId) {
    let mut parts = line.split_whitespace();
    match parts.next() {
        None => {}
        Some("help") => {
            println!("Available Commands:");
            for command in COMMANDS {
                println!("{}: {}", command.0, command.1);
            }
            println!("");
        }
        Some("echo") => {
            for w in parts {
                print!("{w} ");
            }
            println!();
        }
        Some("clear") => {
            x86_64::instructions::interrupts::without_interrupts(|| {
                let mut writer = crate::vga_buffer::WRITER.lock();
                writer.clear_screen();
                writer.update_cursor();
            });
        }
        Some("uptime") => {
            let (hr, min, sec) = uptime();
            println!("{}h {}m {}s", hr, min, sec);
        }
        Some("meminfo") => {
            let (used, free, total) = heap_usage();
            println!(
                "heap: {} / {} KiB used ({}%)",
                used,
                total,
                used * 100 / total
            );
            println!("free: {} KiB\n", free);
        }
        Some("riasfetch") => {
            let (hr, min, sec) = uptime();
            let (used, _free, total) = heap_usage();
            println!("os: riasOS");
            println!("kernel: rias");
            println!("shell: riash");
            println!("uptime: {}h {}m {}s", hr, min, sec);
            println!(
                "memory usage: {} / {} KiB used ({}%)",
                used,
                total,
                used * 100 / total
            );
            println!("created by: uttkarzsh");
            println!("code: https://github.com/uttkarzsh/rias\n");
        }
        Some("reboot") => {
            crate::reboot();
        }
        Some("exit" | "shutdown") => {
            crate::shutdown();
        }
        Some("ls") => report("ls", fs_commands::ls(parts.next(), *cwd)),
        Some("cd") => report("cd", fs_commands::cd(parts.next(), cwd)),
        Some("pwd") => report("pwd", fs_commands::pwd(*cwd)),
        Some("mkdir") => report("mkdir", fs_commands::mkdir(parts.next(), *cwd)),
        Some("touch") => report("touch", fs_commands::touch(parts.next(), *cwd)),
        Some("cat") => report("cat", fs_commands::cat(parts.next(), *cwd)),
        Some("write") => report("write", fs_commands::write(rest_of_line(line), *cwd)),
        Some("append") => report("append", fs_commands::append(rest_of_line(line), *cwd)),
        Some("rm") => report("rm", fs_commands::rm(parts.next(), *cwd)),
        Some("rmdir") => report("rmdir", fs_commands::rmdir(parts.next(), *cwd)),
        Some(cmd) => {
            println!("command not found: {cmd}");
        }
    }
}
