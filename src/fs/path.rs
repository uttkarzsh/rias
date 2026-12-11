use super::{FsError, InodeId, ROOT, RiasFS};
use alloc::{string::String, vec::Vec};

pub fn resolve(fs: &RiasFS, cwd: InodeId, path: &str) -> Result<InodeId, FsError> {
    let mut current = if path.starts_with('/') { ROOT } else { cwd };
    fs.get(current).ok_or(FsError::NotFound)?;

    for part in path.split('/') {
        match part {
            "" => {}
            // "file/.." is NotADirectory, not the file's parent
            "." => {
                fs.entries(current)?;
            }
            ".." => {
                fs.entries(current)?;
                current = fs.get(current).ok_or(FsError::NotFound)?.parent;
            }
            name => current = fs.lookup(current, name)?,
        }
    }
    Ok(current)
}

/// "/home/docs" -> (id of /home, "docs"). only the directory has to exist
pub fn resolve_parent<'p>(
    fs: &RiasFS,
    cwd: InodeId,
    path: &'p str,
) -> Result<(InodeId, &'p str), FsError> {
    let path = path.trim_end_matches('/');
    match path.rsplit_once('/') {
        // "/docs"
        Some(("", name)) => Ok((ROOT, name)),
        Some((dir, name)) => Ok((resolve(fs, cwd, dir)?, name)),
        None => Ok((cwd, path)),
    }
}

/// absolute path of id, "/" for the root
pub fn path_of(fs: &RiasFS, id: InodeId) -> String {
    let mut names = Vec::new();
    let mut current = id;
    while let Some(name) = fs.name_of(current) {
        names.push(name);
        current = fs.get(current).map_or(ROOT, |inode| inode.parent);
    }

    if names.is_empty() {
        return String::from("/");
    }
    let mut path = String::new();
    for name in names.iter().rev() {
        path.push('/');
        path.push_str(name);
    }
    path
}
