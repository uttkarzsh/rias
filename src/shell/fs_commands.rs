//! each command locks FILESYS once. don't call one from another while holding it

use crate::{
    fs::{
        FILESYS, FsError, InodeId, Kind, MAX_NAME, ROOT, RiasFS,
        path::{path_of, resolve, resolve_parent},
    },
    print, println,
};
use alloc::{string::String, vec::Vec};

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
    let fs = FILESYS.lock();
    let dir = resolve(&fs, cwd, path.unwrap_or("."))?;
    let entries = fs.entries(dir)?;

    for (name, &id) in entries {
        if let Some(Kind::Directory(_)) = fs.get(id).map(|inode| &inode.kind) {
            println!("{name}/");
        }
    }
    for (name, &id) in entries {
        if let Some(Kind::File(data)) = fs.get(id).map(|inode| &inode.kind) {
            println!("{name:<width$}{} B", data.len(), width = MAX_NAME + 2);
        }
    }
    Ok(())
}

pub fn cd(path: Option<&str>, cwd: &mut InodeId) -> Result<(), FsError> {
    let Some(path) = path else {
        *cwd = ROOT;
        return Ok(());
    };
    let fs = FILESYS.lock();
    let id = resolve(&fs, *cwd, path)?;
    // NotADirectory for a file
    fs.entries(id)?;
    *cwd = id;
    Ok(())
}

pub fn pwd(cwd: InodeId) -> Result<(), FsError> {
    let fs = FILESYS.lock();
    println!("{}", path_of(&fs, cwd));
    Ok(())
}

pub fn mkdir(path: Option<&str>, cwd: InodeId) -> Result<(), FsError> {
    let Some(path) = path else {
        return usage("mkdir <path>");
    };
    let mut fs = FILESYS.lock();
    let (dir, name) = resolve_parent(&fs, cwd, path)?;
    fs.create_dir(dir, name)?;
    Ok(())
}

pub fn touch(path: Option<&str>, cwd: InodeId) -> Result<(), FsError> {
    let Some(path) = path else {
        return usage("touch <path>");
    };
    let mut fs = FILESYS.lock();
    let (dir, name) = resolve_parent(&fs, cwd, path)?;
    match fs.create_file(dir, name) {
        Ok(_) | Err(FsError::AlreadyExists) => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn cat(path: Option<&str>, cwd: InodeId) -> Result<(), FsError> {
    let Some(path) = path else {
        return usage("cat <path>");
    };
    let fs = FILESYS.lock();
    let id = resolve(&fs, cwd, path)?;
    let bytes = fs.read(id)?;
    print!("{}", String::from_utf8_lossy(bytes));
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
    let id = match resolve(&fs, cwd, path) {
        Ok(id) => id,
        Err(FsError::NotFound) => {
            let (dir, name) = resolve_parent(&fs, cwd, path)?;
            fs.create_file(dir, name)?
        }
        Err(e) => return Err(e),
    };
    if append {
        fs.append(id, &data)
    } else {
        fs.write(id, &data)
    }
}

pub fn rm(path: Option<&str>, cwd: InodeId) -> Result<(), FsError> {
    let Some(path) = path else {
        return usage("rm <path>");
    };
    let mut fs = FILESYS.lock();
    let (dir, name) = resolve_parent(&fs, cwd, path)?;
    let id = fs.lookup(dir, name)?;
    if let Some(Kind::Directory(_)) = fs.get(id).map(|inode| &inode.kind) {
        return Err(FsError::IsADirectory);
    }
    fs.remove(dir, name)
}

pub fn rmdir(path: Option<&str>, cwd: InodeId) -> Result<(), FsError> {
    let Some(path) = path else {
        return usage("rmdir <path>");
    };
    let mut fs = FILESYS.lock();
    let (dir, name) = resolve_parent(&fs, cwd, path)?;
    let id = fs.lookup(dir, name)?;
    // NotADirectory for a file
    fs.entries(id)?;
    if is_within(&fs, cwd, id) {
        println!("rmdir: {path}: you are inside it (cd out first)");
        return Ok(());
    }
    fs.remove(dir, name)
}

/// true if id is ancestor or below it
fn is_within(fs: &RiasFS, id: InodeId, ancestor: InodeId) -> bool {
    let mut current = id;
    loop {
        if current == ancestor {
            return true;
        }
        if current == ROOT {
            return false;
        }
        current = fs.get(current).map_or(ROOT, |inode| inode.parent);
    }
}
