use alloc::{collections::BTreeMap, string::String, vec::Vec};
use core::fmt;
use spin::Mutex;

pub type InodeId = usize;

pub const ROOT: InodeId = 0;

pub const MAX_NAME: usize = 32;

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
    InvalidName,
}

impl fmt::Display for FsError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let msg = match self {
            FsError::NotFound => "not found",
            FsError::AlreadyExists => "already exists",
            FsError::NotADirectory => "not a directory",
            FsError::InvalidName => "invalid name",
        };
        f.write_str(msg)
    }
}

pub struct RiasFS {
    inodes: Vec<Option<Inode>>,
}

impl Default for RiasFS {
    fn default() -> Self {
        Self::new()
    }
}

impl RiasFS {
    pub const fn new() -> Self {
        RiasFS { inodes: Vec::new() }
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
