use alloc::{collections::BTreeMap, string::String, vec::Vec};
use core::fmt;
use spin::Mutex;

pub mod path;

pub type InodeId = usize;

pub const ROOT: InodeId = 0;

pub const MAX_NAME: usize = 32;

/// max total bytes of all files, so writes can't use up the heap
pub const QUOTA: usize = 32 * 1024;

pub enum Kind {
    File(Vec<u8>),
    Directory(BTreeMap<String, InodeId>),
}

pub struct Inode {
    pub kind: Kind,
    pub parent: InodeId,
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

    fn create_root(&mut self) {
        if self.inodes.is_empty() {
            self.inodes.push(Some(Inode {
                kind: Kind::Directory(BTreeMap::new()),
                parent: ROOT,
            }));
        }
    }

    pub fn get(&self, id: InodeId) -> Option<&Inode> {
        self.inodes.get(id)?.as_ref()
    }

    fn get_mut(&mut self, id: InodeId) -> Option<&mut Inode> {
        self.inodes.get_mut(id)?.as_mut()
    }

    pub fn entries(&self, dir: InodeId) -> Result<&BTreeMap<String, InodeId>, FsError> {
        match &self.get(dir).ok_or(FsError::NotFound)?.kind {
            Kind::Directory(entries) => Ok(entries),
            Kind::File(_) => Err(FsError::NotADirectory),
        }
    }

    fn entries_mut(&mut self, dir: InodeId) -> Result<&mut BTreeMap<String, InodeId>, FsError> {
        match &mut self.get_mut(dir).ok_or(FsError::NotFound)?.kind {
            Kind::Directory(entries) => Ok(entries),
            Kind::File(_) => Err(FsError::NotADirectory),
        }
    }

    pub fn lookup(&self, dir: InodeId, name: &str) -> Result<InodeId, FsError> {
        self.entries(dir)?
            .get(name)
            .copied()
            .ok_or(FsError::NotFound)
    }

    pub fn create_file(&mut self, parent: InodeId, name: &str) -> Result<InodeId, FsError> {
        self.create(parent, name, Kind::File(Vec::new()))
    }

    pub fn create_dir(&mut self, parent: InodeId, name: &str) -> Result<InodeId, FsError> {
        self.create(parent, name, Kind::Directory(BTreeMap::new()))
    }

    fn create(&mut self, parent: InodeId, name: &str, kind: Kind) -> Result<InodeId, FsError> {
        validate_name(name)?;
        if self.entries(parent)?.contains_key(name) {
            return Err(FsError::AlreadyExists);
        }
        let id = self.alloc_inode(Inode { kind, parent });
        self.entries_mut(parent)?.insert(String::from(name), id);
        Ok(id)
    }

    pub fn read(&self, id: InodeId) -> Result<&[u8], FsError> {
        match &self.get(id).ok_or(FsError::NotFound)?.kind {
            Kind::File(data) => Ok(data),
            Kind::Directory(_) => Err(FsError::IsADirectory),
        }
    }

    fn file_mut(&mut self, id: InodeId) -> Result<&mut Vec<u8>, FsError> {
        match &mut self.get_mut(id).ok_or(FsError::NotFound)?.kind {
            Kind::File(data) => Ok(data),
            Kind::Directory(_) => Err(FsError::IsADirectory),
        }
    }

    pub fn write(&mut self, id: InodeId, bytes: &[u8]) -> Result<(), FsError> {
        let old_len = self.read(id)?.len();
        self.charge(old_len, bytes.len())?;
        // new vec so a shrinking file frees its old buffer
        *self.file_mut(id)? = bytes.to_vec();
        Ok(())
    }

    pub fn append(&mut self, id: InodeId, bytes: &[u8]) -> Result<(), FsError> {
        let old_len = self.read(id)?.len();
        self.charge(old_len, old_len + bytes.len())?;
        self.file_mut(id)?.extend_from_slice(bytes);
        Ok(())
    }

    /// NoSpace (and no change) if the new size goes over QUOTA
    fn charge(&mut self, old_len: usize, new_len: usize) -> Result<(), FsError> {
        // can't underflow: used_bytes includes old_len
        let total = self.used_bytes - old_len + new_len;
        if total > QUOTA {
            return Err(FsError::NoSpace);
        }
        self.used_bytes = total;
        Ok(())
    }

    /// dirs must be empty. root can't be removed, no dir has an entry for it
    pub fn remove(&mut self, dir: InodeId, name: &str) -> Result<(), FsError> {
        let id = self.lookup(dir, name)?;
        let freed = match &self.get(id).ok_or(FsError::NotFound)?.kind {
            Kind::Directory(entries) if !entries.is_empty() => return Err(FsError::NotEmpty),
            Kind::Directory(_) => 0,
            Kind::File(data) => data.len(),
        };
        self.entries_mut(dir)?.remove(name);
        self.inodes[id] = None;
        self.used_bytes -= freed;
        Ok(())
    }

    /// None for the root
    pub fn name_of(&self, id: InodeId) -> Option<&str> {
        if id == ROOT {
            return None;
        }
        let parent = self.get(id)?.parent;
        self.entries(parent)
            .ok()?
            .iter()
            .find(|(_, child)| **child == id)
            .map(|(name, _)| name.as_str())
    }

    /// stores `inode` in the first free slot, or at the end, and returns its id
    fn alloc_inode(&mut self, inode: Inode) -> InodeId {
        match self.inodes.iter().position(Option::is_none) {
            Some(id) => {
                self.inodes[id] = Some(inode);
                id
            }
            None => {
                self.inodes.push(Some(inode));
                self.inodes.len() - 1
            }
        }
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
