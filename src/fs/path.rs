use super::{FileSystem, FsError, InodeId, ROOT};
use alloc::{format, string::String};

pub fn resolve(fs: &mut dyn FileSystem, cwd: InodeId, path: &str) -> Result<InodeId, FsError> {
    let mut current = if path.starts_with('/') { ROOT } else { cwd };
    fs.stat(current)?;

    for part in path.split('/') {
        match part {
            "" => {}
            // "file/.." is NotADirectory, not the file's parent
            "." | ".." => {
                let stat = fs.stat(current)?;
                if !stat.is_dir {
                    return Err(FsError::NotADirectory);
                }
                if part == ".." {
                    current = stat.parent;
                }
            }
            name => current = fs.lookup(current, name)?,
        }
    }
    Ok(current)
}

/// "/home/docs" -> (id of /home, "docs"). only the directory has to exist
pub fn resolve_parent<'p>(
    fs: &mut dyn FileSystem,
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
pub fn path_of(fs: &mut dyn FileSystem, id: InodeId) -> Result<String, FsError> {
    let mut path = String::new();
    let mut current = id;
    while current != ROOT {
        let parent = fs.stat(current)?.parent;
        let entries = fs.entries(parent)?;
        let (name, _) = entries
            .iter()
            .find(|(_, child)| *child == current)
            .ok_or(FsError::NotFound)?;
        path = format!("/{name}{path}");
        current = parent;
    }
    if path.is_empty() {
        path.push('/');
    }
    Ok(path)
}
