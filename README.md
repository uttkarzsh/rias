<h1 align="center"> riasOS </h1>
 <p align="center">
  <i>A hobby x86_64 operating system, written from scratch in Rust.</i>
</p>

<p align="center">
  <img src="https://github.com/user-attachments/assets/b407aa79-4af9-49b3-a7a2-2fb7e4dd7d80" alt="riasOS: crimson kerneled edition" width="640">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/arch-x86--64-0071C5?style=for-the-badge&logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0ibm9uZSIgc3Ryb2tlPSJ3aGl0ZSIgc3Ryb2tlLXdpZHRoPSIyIiBzdHJva2UtbGluZWNhcD0icm91bmQiIHN0cm9rZS1saW5lam9pbj0icm91bmQiPjxyZWN0IHg9IjUiIHk9IjUiIHdpZHRoPSIxNCIgaGVpZ2h0PSIxNCIgcng9IjIiLz48cmVjdCB4PSI5IiB5PSI5IiB3aWR0aD0iNiIgaGVpZ2h0PSI2Ii8%2BPHBhdGggZD0iTTkgMnYzTTE1IDJ2M005IDE5djNNMTUgMTl2M00yIDloM00yIDE1aDNNMTkgOWgzTTE5IDE1aDMiLz48L3N2Zz4%3D" alt="arch: x86-64">
  <img src="https://img.shields.io/badge/runs%20in-QEMU-C21325?style=for-the-badge&logo=qemu&logoColor=white" alt="runs in: QEMU">
  <img src="https://img.shields.io/badge/Rust-nightly-F74C00?style=for-the-badge&logo=rust&logoColor=white" alt="Rust: nightly">
  <a href="https://github.com/uttkarzsh"><img src="https://img.shields.io/badge/creator-uttkarzsh-000000?style=for-the-badge&logo=github&logoColor=white" alt="creator: uttkarzsh"></a>
</p><br>


riasOS is my way of learning how operating systems work: boot, interrupts, paging, allocators and multitasking, built one piece at a time with no standard library underneath. It boots in QEMU into **riash**, its own shell, with an in-memory filesystem to play with.

## What it can do

- **Boots on x86_64** through the `bootloader` crate and runs in QEMU
- **Prints to the screen** in VGA text mode, with colours and a blinking cursor, and logs over the serial port
- **Handles interrupts:** CPU exceptions (breakpoint, page fault, double fault on its own stack), the timer and the keyboard
- **Manages memory:** 4-level paging, a frame allocator built from the boot memory map, and a 100 KiB heap, so `Box`, `Vec` and `String` work
- **Runs async tasks** on a cooperative executor driven by `async`/`await`
- **riaFS:** an in-memory filesystem with directories and paths
- **riash:** an interactive shell with support for the following commands:

| Category | Commands |
| --- | --- |
| **System** | `help` `echo` `clear` `uptime` `meminfo` `riasfetch` `reboot` `shutdown` |
| **Files** | `ls` `cd` `pwd` `mkdir` `touch` `cat` `write` `append` `rm` `rmdir` |

## What it can't do (yet)

- [ ] **Keep files across reboots:** riaFS lives in RAM. Next: a disk driver and an on-disk format
- [ ] **Run programs:** everything runs in the kernel. Next: user mode, processes and system calls
- [ ] **Preemptive multitasking:** tasks only switch at an `.await`
- [ ] **Shell comforts:** command history, arrow keys, tab completion
- [ ] **Real hardware:** BIOS boot in QEMU only. No UEFI, a single CPU core

## Running it

You need nightly Rust (picked up automatically from `rust-toolchain.toml`), QEMU, and:

```sh
rustup component add rust-src llvm-tools-preview
cargo install bootimage
```

Then:

```sh
cargo run     # boot riasOS in QEMU
cargo test    # run the kernel's tests in QEMU
```

## References

- [Writing an OS in Rust](https://os.phil-opp.com/) by Philipp Oppermann
