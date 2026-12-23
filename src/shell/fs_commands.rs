//! each command locks FILESYS once. don't call one from another while holding it

use crate::{
    fs::{
        FILESYS, FileSystem, FsError, InodeId, MAX_NAME, ROOT,
        path::{path_of, resolve, resolve_parent},
    },
    print, println,
};
use alloc::{string::String, vec, vec::Vec};

/// prints "cmd: error" if the command failed
pub fn report(cmd: &str, result: Result<(), FsError>) {
    if let Err(e) = result {
        println!("{cmd}: {e}");
    }
}

/// rest of the line after the command word, keeping inner spaces
pub fn rest_of_line(line: &str) -> &str {
    line.trim_start()
        .split_once(char::is_whitespace)
        .map_or("", |(_, rest)| rest.trim_start())
}

fn usage(text: &str) -> Result<(), FsError> {
    println!("usage: {text}");
    Ok(())
}

pub fn ls(path: Option<&str>, cwd: InodeId) -> Result<(), FsError> {
    let mut fs = FILESYS.lock();
    let dir = resolve(&mut *fs, cwd, path.unwrap_or("."))?;
    let mut files = Vec::new();
    for (name, id) in fs.entries(dir)? {
        let stat = fs.stat(id)?;
        if stat.is_dir {
            println!("{name}/");
        } else {
            files.push((name, stat.size));
        }
    }
    for (name, size) in files {
        println!("{name:<width$}{size} B", width = MAX_NAME + 2);
    }
    Ok(())
}

pub fn cd(path: Option<&str>, cwd: &mut InodeId) -> Result<(), FsError> {
    let Some(path) = path else {
        *cwd = ROOT;
        return Ok(());
    };
    let mut fs = FILESYS.lock();
    let id = resolve(&mut *fs, *cwd, path)?;
    if !fs.stat(id)?.is_dir {
        return Err(FsError::NotADirectory);
    }
    *cwd = id;
    Ok(())
}

pub fn pwd(cwd: InodeId) -> Result<(), FsError> {
    let mut fs = FILESYS.lock();
    println!("{}", path_of(&mut *fs, cwd)?);
    Ok(())
}

pub fn mkdir(path: Option<&str>, cwd: InodeId) -> Result<(), FsError> {
    let Some(path) = path else {
        return usage("mkdir <path>");
    };
    let mut fs = FILESYS.lock();
    let (dir, name) = resolve_parent(&mut *fs, cwd, path)?;
    fs.create(dir, name, true)?;
    Ok(())
}

pub fn touch(path: Option<&str>, cwd: InodeId) -> Result<(), FsError> {
    let Some(path) = path else {
        return usage("touch <path>");
    };
    let mut fs = FILESYS.lock();
    let (dir, name) = resolve_parent(&mut *fs, cwd, path)?;
    match fs.create(dir, name, false) {
        Ok(_) | Err(FsError::AlreadyExists) => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn cat(path: Option<&str>, cwd: InodeId) -> Result<(), FsError> {
    let Some(path) = path else {
        return usage("cat <path>");
    };
    let mut fs = FILESYS.lock();
    let id = resolve(&mut *fs, cwd, path)?;
    let mut bytes = vec![0; fs.stat(id)?.size];
    fs.read_at(id, 0, &mut bytes)?;
    print!("{}", String::from_utf8_lossy(&bytes));
    if !bytes.is_empty() && !bytes.ends_with(b"\n") {
        println!();
    }
    Ok(())
}

pub fn write(args: &str, cwd: InodeId) -> Result<(), FsError> {
    put(args, cwd, false)
}

pub fn append(args: &str, cwd: InodeId) -> Result<(), FsError> {
    put(args, cwd, true)
}

fn put(args: &str, cwd: InodeId, append: bool) -> Result<(), FsError> {
    let (path, text) = args.split_once(' ').unwrap_or((args, ""));
    if path.is_empty() {
        return usage(if append {
            "append <path> <text>"
        } else {
            "write <path> <text>"
        });
    }

    // stored as lines, so append adds a new line
    let mut data = Vec::from(text.as_bytes());
    if !data.is_empty() {
        data.push(b'\n');
    }

    let mut fs = FILESYS.lock();
    let id = match resolve(&mut *fs, cwd, path) {
        Ok(id) => id,
        Err(FsError::NotFound) => {
            let (dir, name) = resolve_parent(&mut *fs, cwd, path)?;
            fs.create(dir, name, false)?
        }
        Err(e) => return Err(e),
    };
    if append {
        let size = fs.stat(id)?.size;
        fs.write_at(id, size, &data)
    } else {
        // truncate last, so a full disk leaves the old contents alone
        fs.write_at(id, 0, &data)?;
        fs.truncate(id, data.len())
    }
}

pub fn rm(path: Option<&str>, cwd: InodeId) -> Result<(), FsError> {
    let Some(path) = path else {
        return usage("rm <path>");
    };
    let mut fs = FILESYS.lock();
    let (dir, name) = resolve_parent(&mut *fs, cwd, path)?;
    let id = fs.lookup(dir, name)?;
    if fs.stat(id)?.is_dir {
        return Err(FsError::IsADirectory);
    }
    fs.remove(dir, name)
}

pub fn rmdir(path: Option<&str>, cwd: InodeId) -> Result<(), FsError> {
    let Some(path) = path else {
        return usage("rmdir <path>");
    };
    let mut fs = FILESYS.lock();
    let (dir, name) = resolve_parent(&mut *fs, cwd, path)?;
    let id = fs.lookup(dir, name)?;
    if !fs.stat(id)?.is_dir {
        return Err(FsError::NotADirectory);
    }
    if is_within(&mut *fs, cwd, id)? {
        println!("rmdir: {path}: you are inside it (cd out first)");
        return Ok(());
    }
    fs.remove(dir, name)
}

/// true if id is ancestor or below it
fn is_within(fs: &mut dyn FileSystem, id: InodeId, ancestor: InodeId) -> Result<bool, FsError> {
    let mut current = id;
    while current != ancestor {
        if current == ROOT {
            return Ok(false);
        }
        current = fs.stat(current)?.parent;
    }
    Ok(true)
}
