#![no_std]
#![no_main]

extern crate alloc;

use bootloader::{BootInfo, entry_point};
use core::panic::PanicInfo;
use rias::{QemuExitCode, exit_qemu, serial_print, serial_println};

entry_point!(main);

fn main(boot_info: &'static BootInfo) -> ! {
    serial_print!("invalid_opcode::invalid_opcode...\t");
    rias::init();
    rias::init_memory(boot_info);
    unsafe { core::arch::asm!("ud2", options(noreturn)) };
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    if !alloc::format!("{info}").contains("INVALID OPCODE") {
        rias::test_panic_handler(info);
    }
    serial_println!("[ok]");
    exit_qemu(QemuExitCode::Success);
    rias::hlt_loop();
}
