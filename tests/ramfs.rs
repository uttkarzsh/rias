#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(rias::test_runner)]
#![reexport_test_harness_main = "test_main"]

extern crate alloc;

use alloc::{format, vec};
use bootloader::{BootInfo, entry_point};
use core::panic::PanicInfo;
use rias::fs::{
    FileSystem, FsError, MAX_INODES, MAX_NAME, QUOTA, ROOT, RiasFS,
    path::{path_of, resolve, resolve_parent},
};

entry_point!(main);

fn main(boot_info: &'static BootInfo) -> ! {
    rias::init();
    rias::init_memory(boot_info);
    test_main();
    rias::hlt_loop();
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    rias::test_panic_handler(info)
}

fn new_fs() -> RiasFS {
    let mut fs = RiasFS::new();
    fs.create_root();
    fs
}

#[test_case]
fn create_and_lookup() {
    let mut fs = new_fs();
    let a = fs.create(ROOT, "a", false).unwrap();
    assert_eq!(fs.lookup(ROOT, "a"), Ok(a));
    assert_eq!(fs.lookup(ROOT, "b"), Err(FsError::NotFound));
    assert_eq!(fs.create(ROOT, "a", true), Err(FsError::AlreadyExists));
    assert_eq!(fs.create(a, "b", false), Err(FsError::NotADirectory));
}

#[test_case]
fn invalid_names() {
    let mut fs = new_fs();
    let long = "x".repeat(MAX_NAME + 1);
    for name in ["", ".", "..", "a/b", &long] {
        assert_eq!(fs.create(ROOT, name, false), Err(FsError::InvalidName));
    }
}

#[test_case]
fn write_read_truncate() {
    let mut fs = new_fs();
    let id = fs.create(ROOT, "a", false).unwrap();
    let mut buf = [0; 16];
    fs.write_at(id, 0, b"hello").unwrap();
    fs.write_at(id, 5, b" world").unwrap();
    assert_eq!(fs.read_at(id, 0, &mut buf), Ok(11));
    assert_eq!(&buf[..11], b"hello world");
    assert_eq!(fs.read_at(id, 11, &mut buf), Ok(0));
    assert_eq!(fs.read_at(id, 100, &mut buf), Ok(0));
    fs.truncate(id, 5).unwrap();
    assert_eq!(fs.stat(id).unwrap().size, 5);
    assert_eq!(fs.write_at(ROOT, 0, b"x"), Err(FsError::IsADirectory));
}

#[test_case]
fn quota() {
    let mut fs = new_fs();
    let a = fs.create(ROOT, "a", false).unwrap();
    let b = fs.create(ROOT, "b", false).unwrap();
    fs.write_at(a, 0, &vec![1; QUOTA]).unwrap();
    assert_eq!(fs.write_at(b, 0, b"x"), Err(FsError::NoSpace));
    assert_eq!(fs.write_at(a, QUOTA, b"x"), Err(FsError::NoSpace));
    assert_eq!(fs.stat(a).unwrap().size, QUOTA);
    fs.truncate(a, QUOTA - 1).unwrap();
    fs.write_at(b, 0, b"x").unwrap();
    fs.remove(ROOT, "a").unwrap();
    fs.write_at(b, 0, &vec![1; QUOTA]).unwrap();
}

#[test_case]
fn inode_limit_and_reuse() {
    let mut fs = new_fs();
    for i in 1..MAX_INODES {
        fs.create(ROOT, &format!("{i}"), true).unwrap();
    }
    assert_eq!(fs.create(ROOT, "x", false), Err(FsError::NoSpace));
    let id = fs.lookup(ROOT, "7").unwrap();
    fs.remove(ROOT, "7").unwrap();
    assert_eq!(fs.create(ROOT, "x", false), Ok(id));
}

#[test_case]
fn remove_needs_an_empty_dir() {
    let mut fs = new_fs();
    let dir = fs.create(ROOT, "dir", true).unwrap();
    fs.create(dir, "a", false).unwrap();
    assert_eq!(fs.remove(ROOT, "dir"), Err(FsError::NotEmpty));
    fs.remove(dir, "a").unwrap();
    fs.remove(ROOT, "dir").unwrap();
    assert_eq!(fs.stat(dir), Err(FsError::NotFound));
}

#[test_case]
fn paths() {
    let mut fs = new_fs();
    let home = fs.create(ROOT, "home", true).unwrap();
    let docs = fs.create(home, "docs", true).unwrap();
    let file = fs.create(docs, "a", false).unwrap();
    let fs = &mut fs;

    assert_eq!(resolve(fs, ROOT, ".."), Ok(ROOT));
    assert_eq!(resolve(fs, docs, "/"), Ok(ROOT));
    assert_eq!(resolve(fs, docs, "../docs/./a"), Ok(file));
    assert_eq!(resolve(fs, ROOT, "home//docs/"), Ok(docs));
    assert_eq!(resolve(fs, docs, "a/.."), Err(FsError::NotADirectory));
    assert_eq!(resolve(fs, docs, "a/b"), Err(FsError::NotADirectory));
    assert_eq!(resolve(fs, docs, "nope"), Err(FsError::NotFound));

    assert_eq!(resolve_parent(fs, docs, "/x"), Ok((ROOT, "x")));
    assert_eq!(resolve_parent(fs, docs, "x"), Ok((docs, "x")));
    assert_eq!(resolve_parent(fs, ROOT, "home/x/"), Ok((home, "x")));

    assert_eq!(path_of(fs, ROOT).unwrap(), "/");
    assert_eq!(path_of(fs, file).unwrap(), "/home/docs/a");
}
