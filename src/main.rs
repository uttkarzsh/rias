#![no_std] // no rust standard library
#![no_main] // no main entry point
#![reexport_test_harness_main = "test_main"]
#![feature(custom_test_frameworks)]
#![test_runner(rias::test_runner)]

extern crate alloc;

use bootloader::{BootInfo, entry_point};
use core::panic::PanicInfo;
use rias::fs;
#[cfg(not(test))]
use rias::task::{Task, executor::Executor};

entry_point!(kernel_main);

fn kernel_main(boot_info: &'static BootInfo) -> ! {
    rias::init();
    rias::init_memory(boot_info);
    fs::init();

    // run tests before the executor: `executor.run()` never returns
    #[cfg(test)]
    {
        test_main();
        rias::hlt_loop();
    }

    #[cfg(not(test))]
    {
        let mut executor = Executor::new();
        executor.spawn(Task::new(rias::shell::run()));
        executor.run();
    }
}

#[cfg(not(test))]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    rias::println!("{}", info);
    rias::hlt_loop();
}

#[cfg(test)]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    rias::test_panic_handler(info);
}
