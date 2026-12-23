use alloc::{collections::BTreeMap, string::String, vec::Vec};
use core::fmt;
use spin::Mutex;

pub mod path;

pub type InodeId = usize;

pub const ROOT: InodeId = 0;

pub const MAX_NAME: usize = 32;

/// max total bytes of all files, so writes can't use up the heap
pub const QUOTA: usize = 32 * 1024;

pub const MAX_INODES: usize = 256;

enum Kind {
    File(Vec<u8>),
    Directory(BTreeMap<String, InodeId>),
}

struct Inode {
    kind: Kind,
    parent: InodeId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stat {
    pub is_dir: bool,
    pub size: usize,
    pub parent: InodeId,
}

pub trait FileSystem: Send {
    fn stat(&mut self, id: InodeId) -> Result<Stat, FsError>;
    fn lookup(&mut self, dir: InodeId, name: &str) -> Result<InodeId, FsError>;
    fn entries(&mut self, dir: InodeId) -> Result<Vec<(String, InodeId)>, FsError>;
    fn create(&mut self, dir: InodeId, name: &str, is_dir: bool) -> Result<InodeId, FsError>;
    /// dirs must be empty
    fn remove(&mut self, dir: InodeId, name: &str) -> Result<(), FsError>;
    /// returns the number of bytes read, 0 at the end of the file
    fn read_at(&mut self, id: InodeId, offset: usize, buf: &mut [u8]) -> Result<usize, FsError>;
    fn write_at(&mut self, id: InodeId, offset: usize, bytes: &[u8]) -> Result<(), FsError>;
    /// shrinks the file to `size`
    fn truncate(&mut self, id: InodeId, size: usize) -> Result<(), FsError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsError {
    NotFound,
    AlreadyExists,
    NotADirectory,
    IsADirectory,
    NotEmpty,
    InvalidName,
    NoSpace,
}

impl fmt::Display for FsError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let msg = match self {
            FsError::NotFound => "not found",
            FsError::AlreadyExists => "already exists",
            FsError::NotADirectory => "not a directory",
            FsError::IsADirectory => "is a directory",
            FsError::NotEmpty => "directory not empty",
            FsError::InvalidName => "invalid name",
            FsError::NoSpace => "no space left",
        };
        f.write_str(msg)
    }
}

pub struct RiasFS {
    inodes: Vec<Option<Inode>>,
    used_bytes: usize,
}

impl Default for RiasFS {
    fn default() -> Self {
        Self::new()
    }
}

impl RiasFS {
    pub const fn new() -> Self {
        RiasFS {
            inodes: Vec::new(),
            used_bytes: 0,
        }
    }

    pub fn create_root(&mut self) {
        if self.inodes.is_empty() {
            self.inodes.push(Some(Inode {
                kind: Kind::Directory(BTreeMap::new()),
                parent: ROOT,
            }));
        }
    }

    fn get(&self, id: InodeId) -> Result<&Inode, FsError> {
        self.inodes
            .get(id)
            .and_then(Option::as_ref)
            .ok_or(FsError::NotFound)
    }

    fn get_mut(&mut self, id: InodeId) -> Result<&mut Inode, FsError> {
        self.inodes
            .get_mut(id)
            .and_then(Option::as_mut)
            .ok_or(FsError::NotFound)
    }

    fn dir(&self, id: InodeId) -> Result<&BTreeMap<String, InodeId>, FsError> {
        match &self.get(id)?.kind {
            Kind::Directory(entries) => Ok(entries),
            Kind::File(_) => Err(FsError::NotADirectory),
        }
    }

    fn dir_mut(&mut self, id: InodeId) -> Result<&mut BTreeMap<String, InodeId>, FsError> {
        match &mut self.get_mut(id)?.kind {
            Kind::Directory(entries) => Ok(entries),
            Kind::File(_) => Err(FsError::NotADirectory),
        }
    }

    fn file(&self, id: InodeId) -> Result<&[u8], FsError> {
        match &self.get(id)?.kind {
            Kind::File(data) => Ok(data),
            Kind::Directory(_) => Err(FsError::IsADirectory),
        }
    }

    fn file_mut(&mut self, id: InodeId) -> Result<&mut Vec<u8>, FsError> {
        match &mut self.get_mut(id)?.kind {
            Kind::File(data) => Ok(data),
            Kind::Directory(_) => Err(FsError::IsADirectory),
        }
    }

    /// stores `inode` in the first free slot, or at the end, and returns its id
    fn alloc_inode(&mut self, inode: Inode) -> Result<InodeId, FsError> {
        if let Some(id) = self.inodes.iter().position(Option::is_none) {
            self.inodes[id] = Some(inode);
            return Ok(id);
        }
        if self.inodes.len() >= MAX_INODES {
            return Err(FsError::NoSpace);
        }
        self.inodes.push(Some(inode));
        Ok(self.inodes.len() - 1)
    }
}

impl FileSystem for RiasFS {
    fn stat(&mut self, id: InodeId) -> Result<Stat, FsError> {
        let inode = self.get(id)?;
        let (is_dir, size) = match &inode.kind {
            Kind::File(data) => (false, data.len()),
            Kind::Directory(_) => (true, 0),
        };
        Ok(Stat {
            is_dir,
            size,
            parent: inode.parent,
        })
    }

    fn lookup(&mut self, dir: InodeId, name: &str) -> Result<InodeId, FsError> {
        self.dir(dir)?.get(name).copied().ok_or(FsError::NotFound)
    }

    fn entries(&mut self, dir: InodeId) -> Result<Vec<(String, InodeId)>, FsError> {
        let entries = self.dir(dir)?.iter();
        Ok(entries.map(|(name, &id)| (name.clone(), id)).collect())
    }

    fn create(&mut self, dir: InodeId, name: &str, is_dir: bool) -> Result<InodeId, FsError> {
        validate_name(name)?;
        if self.dir(dir)?.contains_key(name) {
            return Err(FsError::AlreadyExists);
        }
        let kind = if is_dir {
            Kind::Directory(BTreeMap::new())
        } else {
            Kind::File(Vec::new())
        };
        let id = self.alloc_inode(Inode { kind, parent: dir })?;
        self.dir_mut(dir)?.insert(String::from(name), id);
        Ok(id)
    }

    fn remove(&mut self, dir: InodeId, name: &str) -> Result<(), FsError> {
        let id = self.lookup(dir, name)?;
        let freed = match &self.get(id)?.kind {
            Kind::Directory(entries) if !entries.is_empty() => return Err(FsError::NotEmpty),
            Kind::Directory(_) => 0,
            Kind::File(data) => data.len(),
        };
        self.dir_mut(dir)?.remove(name);
        self.inodes[id] = None;
        self.used_bytes -= freed;
        Ok(())
    }

    fn read_at(&mut self, id: InodeId, offset: usize, buf: &mut [u8]) -> Result<usize, FsError> {
        let data = self.file(id)?.get(offset..).unwrap_or(&[]);
        let n = data.len().min(buf.len());
        buf[..n].copy_from_slice(&data[..n]);
        Ok(n)
    }

    fn write_at(&mut self, id: InodeId, offset: usize, bytes: &[u8]) -> Result<(), FsError> {
        let old_len = self.file(id)?.len();
        let end = offset.checked_add(bytes.len()).ok_or(FsError::NoSpace)?;
        let new_len = old_len.max(end);
        if new_len - old_len > QUOTA - self.used_bytes {
            return Err(FsError::NoSpace);
        }
        self.used_bytes += new_len - old_len;

        let data = self.file_mut(id)?;
        data.resize(new_len, 0);
        data[offset..end].copy_from_slice(bytes);
        Ok(())
    }

    fn truncate(&mut self, id: InodeId, size: usize) -> Result<(), FsError> {
        let data = self.file_mut(id)?;
        let old_len = data.len();
        data.truncate(size);
        data.shrink_to_fit();
        let freed = old_len - data.len();
        self.used_bytes -= freed;
        Ok(())
    }
}

fn validate_name(name: &str) -> Result<(), FsError> {
    let reserved = name == "." || name == "..";
    if name.is_empty() || reserved || name.contains('/') || name.len() > MAX_NAME {
        return Err(FsError::InvalidName);
    }
    Ok(())
}

pub static FILESYS: Mutex<RiasFS> = Mutex::new(RiasFS::new());

pub fn init() {
    FILESYS.lock().create_root();
}
