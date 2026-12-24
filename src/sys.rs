//! Minimal OS integration (memory mapping, page locking, CPU affinity).
//!
//! Frottle does not restrict OS primitives through a syscall whitelist. These
//! wrappers use only the Rust standard library plus direct libc declarations
//! so the crate stays dependency-free.

use std::ffi::c_void;
use std::fs::File;
use std::io;
use std::os::unix::io::AsRawFd;
use std::sync::Arc;

const PROT_READ: i32 = 1;
const MAP_PRIVATE: i32 = 2;
const MAP_FAILED: *mut c_void = usize::MAX as *mut c_void;

extern "C" {
    fn mmap(
        addr: *mut c_void,
        length: usize,
        prot: i32,
        flags: i32,
        fd: i32,
        offset: i64,
    ) -> *mut c_void;
    fn munmap(addr: *mut c_void, length: usize) -> i32;
    fn mlock(addr: *const c_void, length: usize) -> i32;
    fn munlock(addr: *const c_void, length: usize) -> i32;
    fn madvise(addr: *mut c_void, length: usize, advice: i32) -> i32;
    fn syscall(number: i64, ...) -> i64;
    fn sched_setaffinity(pid: i32, cpusetsize: usize, mask: *const u64) -> i32;
    fn open(pathname: *const i8, flags: i32, ...) -> i32;
    fn close(fd: i32) -> i32;
    fn read(fd: i32, buf: *mut c_void, count: usize) -> isize;
    fn posix_memalign(memptr: *mut *mut c_void, alignment: usize, size: usize) -> i32;
    fn free(ptr: *mut c_void);
    fn setsockopt(
        socket: i32,
        level: i32,
        optname: i32,
        optval: *const c_void,
        optlen: u32,
    ) -> i32;
}

/// A read-only memory-mapped file (zero-copy weight/checkpoint access).
pub struct MappedFile {
    ptr: *mut u8,
    len: usize,
}

// The mapping is read-only and immutable for its lifetime, so sharing it
// across threads is sound.
unsafe impl Send for MappedFile {}
unsafe impl Sync for MappedFile {}

impl MappedFile {
    pub fn open(path: &str) -> io::Result<Arc<MappedFile>> {
        let file = File::open(path)?;
        let len = file.metadata()?.len() as usize;
        if len == 0 {
            return Ok(Arc::new(MappedFile {
                ptr: std::ptr::null_mut(),
                len: 0,
            }));
        }
        let ptr = unsafe {
            mmap(
                std::ptr::null_mut(),
                len,
                PROT_READ,
                MAP_PRIVATE,
                file.as_raw_fd(),
                0,
            )
        };
        if ptr == MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        Ok(Arc::new(MappedFile {
            ptr: ptr as *mut u8,
            len,
        }))
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn bytes(&self) -> &[u8] {
        if self.len == 0 || self.ptr.is_null() {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
        }
    }

    pub fn byte_at(&self, index: usize) -> Option<u8> {
        self.bytes().get(index).copied()
    }

    pub fn lock(&self) -> io::Result<()> {
        if self.len == 0 {
            return Ok(());
        }
        let rc = unsafe { mlock(self.ptr as *const c_void, self.len) };
        if rc != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub fn unlock(&self) -> io::Result<()> {
        if self.len == 0 {
            return Ok(());
        }
        let rc = unsafe { munlock(self.ptr as *const c_void, self.len) };
        if rc != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub fn advise(&self, advice: i32) -> io::Result<()> {
        if self.len == 0 {
            return Ok(());
        }
        let rc = unsafe { madvise(self.ptr as *mut c_void, self.len, advice) };
        if rc != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub fn bind_node(&self, node: usize) -> io::Result<()> {
        if self.len == 0 {
            return Ok(());
        }
        if node >= 64 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "numa node index out of range",
            ));
        }
        let mut mask = [0u64; 1];
        mask[0] = 1u64 << node;
        #[cfg(target_arch = "x86_64")]
        const SYS_MBIND: i64 = 237;
        #[cfg(target_arch = "aarch64")]
        const SYS_MBIND: i64 = 235;
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        const SYS_MBIND: i64 = 237;
        // MPOL_BIND = 2
        let rc = unsafe {
            syscall(
                SYS_MBIND,
                self.ptr as *mut c_void,
                self.len,
                2i32,
                mask.as_ptr(),
                node + 1,
                0u32,
            )
        };
        if rc != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

impl Drop for MappedFile {
    fn drop(&mut self) {
        if self.len != 0 && !self.ptr.is_null() {
            unsafe {
                munmap(self.ptr as *mut c_void, self.len);
            }
        }
    }
}

/// Read a file with O_DIRECT using an aligned buffer (Linux direct I/O).
pub fn read_file_direct(path: &str) -> io::Result<Vec<u8>> {
    const O_DIRECT: i32 = 0x4000;
    const ALIGN: usize = 4096;
    let cpath = std::ffi::CString::new(path.as_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "path contains NUL"))?;
    let len = std::fs::metadata(path)?.len() as usize;
    let fd = unsafe { open(cpath.as_ptr(), O_DIRECT) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let result = (|| {
        if len == 0 {
            return Ok(Vec::new());
        }
        let buf_len = len.div_ceil(ALIGN) * ALIGN;
        let mut ptr: *mut c_void = std::ptr::null_mut();
        let rc = unsafe { posix_memalign(&mut ptr, ALIGN, buf_len) };
        if rc != 0 {
            return Err(io::Error::from_raw_os_error(rc));
        }
        let mut offset = 0usize;
        let read_result = (|| {
            while offset < len {
                let want = buf_len - offset;
                let n = unsafe {
                    read(fd, (ptr as *mut u8).add(offset) as *mut c_void, want)
                };
                if n < 0 {
                    return Err(io::Error::last_os_error());
                }
                if n == 0 {
                    break;
                }
                offset += n as usize;
            }
            Ok(())
        })();
        let bytes = match read_result {
            Ok(()) => {
                let n = offset.min(len);
                Ok(unsafe { std::slice::from_raw_parts(ptr as *const u8, n) }.to_vec())
            }
            Err(e) => Err(e),
        };
        unsafe { free(ptr) };
        bytes
    })();
    unsafe { close(fd) };
    result
}

/// Enable or disable SO_ZEROCOPY on a socket (Linux SO_ZEROCOPY = 60).
pub fn set_socket_zero_copy(fd: i32, enable: bool) -> io::Result<()> {
    let value: i32 = if enable { 1 } else { 0 };
    let rc = unsafe {
        setsockopt(
            fd,
            1, // SOL_SOCKET
            60, // SO_ZEROCOPY
            &value as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        )
    };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Pin the current thread to a CPU (Linux sched_setaffinity).
pub fn pin_cpu(cpu: usize) -> io::Result<()> {
    if cpu >= 1024 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "cpu index out of range",
        ));
    }
    let words = cpu / 64 + 1;
    let mut mask = vec![0u64; words];
    mask[cpu / 64] |= 1u64 << (cpu % 64);
    let rc = unsafe { sched_setaffinity(0, words * 8, mask.as_ptr()) };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
