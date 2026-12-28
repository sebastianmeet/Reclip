//! Append-only replay segments. A snapshot pins the same segments as capture;
//! Windows removes each file when the last reference goes away, even on exit.
use bytemuck::{cast_slice, cast_slice_mut, Pod};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, Write},
    os::windows::fs::OpenOptionsExt,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{sync_channel, SyncSender},
        Arc, Mutex,
    },
    thread,
};
use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_DELETE_ON_CLOSE;

type Block<T> = Arc<Mutex<Contents<T>>>;
pub(crate) enum Contents<T> {
    Filling(Vec<T>),
    Disk(File, usize),
}

#[derive(Clone)]
pub enum Packet<T> {
    Ram(Arc<[T]>),
    Segment(Block<T>, usize, usize),
}
impl<T> From<Vec<T>> for Packet<T> {
    fn from(v: Vec<T>) -> Self {
        Self::Ram(v.into())
    }
}
impl<T> Packet<T> {
    pub fn len(&self) -> usize {
        match self {
            Self::Ram(v) => v.len(),
            Self::Segment(_, _, n) => *n,
        }
    }
}

pub type Failed = Arc<dyn Fn() + Send + Sync>;
pub struct Store<T> {
    tx: SyncSender<Block<T>>,
    current: Block<T>,
    capacity: usize,
    failed: Failed,
}

fn persist<T: Pod>(block: Block<T>) -> io::Result<()> {
    static ID: AtomicU64 = AtomicU64::new(0);
    let dir = crate::config::data_dir().join("temp-rust");
    fs::create_dir_all(&dir)?;
    let name = format!(
        "replay-{}-{}.tmp",
        std::process::id(),
        ID.fetch_add(1, Ordering::Relaxed)
    );
    let mut f = OpenOptions::new()
        .create_new(true)
        .read(true)
        .write(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
        .open(dir.join(name))?;
    // This block has already been detached from the live writer.
    let mut data = block.lock().unwrap();
    if let Contents::Filling(v) = &*data {
        f.write_all(cast_slice(v))?;
        *data = Contents::Disk(f, v.len());
    }
    Ok(())
}

impl<T: Pod + Send + Sync> Store<T> {
    pub fn new(bytes: usize, failed: Failed) -> Self {
        let (tx, rx) = sync_channel(4);
        let error = failed.clone();
        thread::spawn(move || {
            for block in rx {
                if Arc::strong_count(&block) == 1 {
                    continue;
                }
                if let Err(e) = persist(block) {
                    crate::config::log(&format!("Replay cache: {e}"));
                    error();
                    break;
                }
            }
        });
        Self {
            tx,
            current: Arc::new(Mutex::new(Contents::Filling(Vec::new()))),
            capacity: bytes / size_of::<T>(),
            failed,
        }
    }

    pub fn put(&mut self, bytes: &[T]) -> Packet<T> {
        let mut contents = self.current.lock().unwrap();
        let Contents::Filling(data) = &mut *contents else {
            unreachable!()
        };
        let start = data.len();
        if start == 0 {
            data.reserve_exact(self.capacity + bytes.len().max(4096));
        } else if start + bytes.len() > data.capacity() {
            data.reserve_exact(bytes.len());
        }
        data.extend_from_slice(bytes);
        let full = data.len() >= self.capacity;
        drop(contents);
        let packet = Packet::Segment(self.current.clone(), start, bytes.len());
        if full {
            let sealed = std::mem::replace(
                &mut self.current,
                Arc::new(Mutex::new(Contents::Filling(Vec::new()))),
            );
            if self.tx.try_send(sealed).is_err() {
                (self.failed)();
            }
        }
        packet
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_and_live_segments() {
        let mut store = Store::<i16>::new(8, Arc::new(|| panic!("disk failure")));
        let first = store.put(&[1, 2]);
        let mut reader = Reader::default();
        assert_eq!(reader.read(&first).unwrap(), &[1, 2]);
        let second = store.put(&[3, 4, 5]);
        let last = store.put(&[6]);
        let Store { tx, .. } = store;
        drop(tx);
        assert_eq!(reader.read(&second).unwrap(), &[3, 4, 5]);
        assert_eq!(reader.read(&last).unwrap(), &[6]);
        assert_eq!(reader.read(&first).unwrap(), &[1, 2]);
    }
}

// Each export streams one segment per track at a time.
#[derive(Default)]
pub struct Reader<T> {
    cached: Option<Block<T>>,
    buf: Vec<T>,
}
impl<T: Pod> Reader<T> {
    pub fn read<'a>(&'a mut self, packet: &'a Packet<T>) -> io::Result<&'a [T]> {
        match packet {
            Packet::Ram(v) => Ok(v),
            Packet::Segment(block, offset, len) => {
                let end = offset + len;
                if self.cached.as_ref().is_none_or(|b| !Arc::ptr_eq(b, block))
                    || self.buf.len() < end
                {
                    self.cached = None;
                    let mut content = block.lock().unwrap();
                    match &mut *content {
                        Contents::Filling(v) => self.buf.clone_from(v),
                        Contents::Disk(file, n) => {
                            self.buf.resize(*n, T::zeroed());
                            file.rewind()?;
                            file.read_exact(cast_slice_mut(&mut self.buf))?;
                        }
                    }
                    self.cached = Some(block.clone());
                }
                Ok(&self.buf[*offset..end])
            }
        }
    }
}
