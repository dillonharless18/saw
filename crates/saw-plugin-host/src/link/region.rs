use std::ffi::{CString, c_char, c_int, c_uint, c_void};
use std::io;
use std::ptr;
use std::sync::atomic::AtomicU32;
use std::sync::atomic::Ordering::{Acquire, Release};

use crate::host_time::HeldTransport;
use crate::plugin::MOST_TURNS;

pub const MOST_FRAMES: usize = 512;
pub(crate) const MOST_NOTES: usize = 1024;
pub(crate) const LAYOUT: u32 = 3;

#[repr(C)]
pub(crate) struct Shared {
    pub layout: AtomicU32,
    pub asked: AtomicU32,
    pub answered: AtomicU32,
    pub frames: AtomicU32,
    pub notes: AtomicU32,
    pub reset_first: AtomicU32,
    pub audio_in: AtomicU32,
    pub transport: HeldTransport,
    pub note_frames: [AtomicU32; MOST_NOTES],
    pub note_words: [AtomicU32; MOST_NOTES],
    pub turns: AtomicU32,
    pub turn_frames: [AtomicU32; MOST_TURNS],
    pub turn_controls: [AtomicU32; MOST_TURNS],
    pub turn_values: [AtomicU32; MOST_TURNS],
    pub left: [AtomicU32; MOST_FRAMES],
    pub right: [AtomicU32; MOST_FRAMES],
}

const READ_AND_WRITE: c_int = 0x2;
const CREATE: c_int = 0x200;
const ONLY_IF_NEW: c_int = 0x800;
const OWNER_ONLY: c_uint = 0o600;
const PROT_READ_WRITE: c_int = 0x1 | 0x2;
const MAP_SHARED: c_int = 0x1;
const NOT_YET_POSTED: c_uint = 0;
const INTERRUPTED: i32 = 4;

unsafe extern "C" {
    fn shm_open(name: *const c_char, oflag: c_int, ...) -> c_int;
    fn shm_unlink(name: *const c_char) -> c_int;
    fn ftruncate(fd: c_int, length: i64) -> c_int;
    fn mmap(addr: *mut c_void, len: usize, prot: c_int, flags: c_int, fd: c_int, offset: i64) -> *mut c_void;
    fn munmap(addr: *mut c_void, len: usize) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn sem_open(name: *const c_char, oflag: c_int, ...) -> *mut c_void;
    fn sem_post(sem: *mut c_void) -> c_int;
    fn sem_wait(sem: *mut c_void) -> c_int;
    fn sem_close(sem: *mut c_void) -> c_int;
    fn sem_unlink(name: *const c_char) -> c_int;
}

const FAILED: *mut c_void = usize::MAX as *mut c_void;

struct Names {
    memory: CString,
    wake: CString,
}

impl Names {
    fn of(name: &str) -> io::Result<Names> {
        let named = |suffix: &str| CString::new(format!("/{name}{suffix}")).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "a region's name holds a nul"));
        Ok(Names { memory: named("m")?, wake: named("w")? })
    }

    fn unlink(&self) {
        unsafe {
            shm_unlink(self.memory.as_ptr());
            sem_unlink(self.wake.as_ptr());
        }
    }
}

pub(crate) struct Region {
    shared: *mut Shared,
    wake: *mut c_void,
    names: Names,
}

unsafe impl Send for Region {}
unsafe impl Sync for Region {}

fn checked(result: c_int) -> io::Result<c_int> {
    if result == -1 { Err(io::Error::last_os_error()) } else { Ok(result) }
}

fn mapped(names: &Names, flags: c_int, creating: bool) -> io::Result<*mut Shared> {
    let descriptor = checked(unsafe { shm_open(names.memory.as_ptr(), flags, OWNER_ONLY) })?;
    let size = size_of::<Shared>();
    let sized = if creating { checked(unsafe { ftruncate(descriptor, size as i64) }) } else { Ok(0) };
    let mapping = sized.map(|_| unsafe { mmap(ptr::null_mut(), size, PROT_READ_WRITE, MAP_SHARED, descriptor, 0) });
    unsafe { close(descriptor) };
    match mapping? {
        failed if failed == FAILED => Err(io::Error::last_os_error()),
        mapping => Ok(mapping.cast()),
    }
}

fn semaphore(names: &Names, flags: c_int) -> io::Result<*mut c_void> {
    match unsafe { sem_open(names.wake.as_ptr(), flags, OWNER_ONLY, NOT_YET_POSTED) } {
        failed if failed == FAILED => Err(io::Error::last_os_error()),
        semaphore => Ok(semaphore),
    }
}

fn mapped_with_its_semaphore(names: &Names, flags: c_int, creating: bool) -> io::Result<(*mut Shared, *mut c_void)> {
    let shared = mapped(names, flags, creating)?;
    let wake = semaphore(names, flags & !READ_AND_WRITE).inspect_err(|_| unsafe {
        munmap(shared.cast(), size_of::<Shared>());
    })?;
    Ok((shared, wake))
}

fn another_layout(found: u32) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("the region was laid out by another build of SAW (layout {found}; this helper reads {LAYOUT})"))
}

impl Region {
    pub fn create(name: &str) -> io::Result<Region> {
        let region = Region::made(name, READ_AND_WRITE | CREATE | ONLY_IF_NEW)?;
        region.shared().layout.store(LAYOUT, Release);
        Ok(region)
    }

    pub fn open(name: &str) -> io::Result<Region> {
        let region = Region::made(name, READ_AND_WRITE)?;
        match region.shared().layout.load(Acquire) {
            LAYOUT => Ok(region),
            found => Err(another_layout(found)),
        }
    }

    fn made(name: &str, flags: c_int) -> io::Result<Region> {
        let names = Names::of(name)?;
        let creating = flags & CREATE != 0;
        let made = mapped_with_its_semaphore(&names, flags, creating);
        if made.is_err() && creating {
            names.unlink();
        }
        let (shared, wake) = made?;
        Ok(Region { shared, wake, names })
    }

    pub fn unlink(&self) {
        self.names.unlink();
    }

    pub fn shared(&self) -> &Shared {
        unsafe { &*self.shared }
    }

    pub fn wake(&self) {
        unsafe { sem_post(self.wake) };
    }

    pub fn sleep_until_woken(&self) -> io::Result<()> {
        loop {
            match checked(unsafe { sem_wait(self.wake) }) {
                Err(error) if error.raw_os_error() == Some(INTERRUPTED) => continue,
                waited => return waited.map(|_| ()),
            }
        }
    }
}

impl Drop for Region {
    fn drop(&mut self) {
        unsafe {
            munmap(self.shared.cast(), size_of::<Shared>());
            sem_close(self.wake);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AN_OLD_SAWS_FIRST_WORD: u32 = 0;
    const SIZE_OF_THE_REGION: usize = 24_672;
    const LAYOUT_SINCE_THE_HELPER_NAMES_THE_KNOB_TAKEN_HOLD_OF: u32 = 3;

    fn a_name(what: &str) -> String {
        format!("saw-t{}-{what}", std::process::id())
    }

    #[test]
    fn a_region_laid_out_by_this_build_opens() {
        let name = a_name("same");
        let made = Region::create(&name).expect("the region is made");
        let opened = Region::open(&name);
        made.unlink();
        assert!(opened.is_ok());
    }

    #[test]
    fn a_region_laid_out_by_a_build_before_layouts_were_named_is_refused_before_anything_in_it_is_read() {
        let name = a_name("other");
        let made = Region::create(&name).expect("the region is made");
        made.shared().layout.store(AN_OLD_SAWS_FIRST_WORD, Release);
        let opened = Region::open(&name);
        made.unlink();
        let refused = opened.err().expect("refused");
        assert_eq!(refused.kind(), io::ErrorKind::InvalidData);
        assert!(refused.to_string().contains("another build of SAW"), "{refused}");
    }

    #[test]
    fn a_change_to_the_regions_size_comes_with_a_new_layout_number() {
        assert_eq!((LAYOUT, size_of::<Shared>()), (LAYOUT_SINCE_THE_HELPER_NAMES_THE_KNOB_TAKEN_HOLD_OF, SIZE_OF_THE_REGION));
    }

    #[test]
    fn the_layout_is_the_regions_first_word_so_any_build_can_read_it() {
        assert_eq!(std::mem::offset_of!(Shared, layout), 0);
    }
}
