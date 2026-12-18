//! The few C functions brisk calls, declared by hand (no libc crate).
//!
//! Every `unsafe` block in brisk lives here or in a module a chapter
//! teaches, and each one carries a `// SAFETY:` comment that says why the
//! call is sound (clippy's `undocumented_unsafe_blocks` lint, which
//! code/tools/brisk-check.sh turns into an error).
//!
//! - macOS: `proc_pid_rusage` (instructions, cycles and P-core cycles for
//!   the whole process; public, documented in <libproc.h> and
//!   <sys/resource.h>, no root) and `pthread_set_qos_class_self_np` (ask the
//!   scheduler for the fast cores).
//! - Linux: `perf_event_open` through the raw `syscall` function, then
//!   `ioctl` to start and stop the counter; the counter itself is read with
//!   std's `File`.

/// The operating system's page size in bytes: the piece of memory it maps
/// at a time (16,384 on macOS on Apple silicon, 4,096 on most Linux).
pub fn page_size() -> usize {
    unsafe extern "C" {
        fn getpagesize() -> std::ffi::c_int;
    }
    // SAFETY: getpagesize takes no arguments, touches no memory of ours
    // and only returns a number (on macOS and on Linux's C library).
    let p = unsafe { getpagesize() };
    if p > 0 { p as usize } else { 4096 }
}

/// Ask Linux to back the pages of `mem` with huge pages of 2 MiB (`on`),
/// or never to (`MADV_HUGEPAGE` or `MADV_NOHUGEPAGE`, Linux's transparent
/// huge pages, chapter 10). Only the whole pages inside `mem` are named.
/// Takes effect for pages not yet touched. true if Linux took the advice;
/// false on other systems, and on a Linux whose setting is `never`.
pub fn huge_pages(mem: &[u32], on: bool) -> bool {
    #[cfg(target_os = "linux")]
    {
        unsafe extern "C" {
            fn madvise(
                addr: *mut std::ffi::c_void,
                len: usize,
                advice: std::ffi::c_int,
            ) -> std::ffi::c_int;
        }
        const MADV_HUGEPAGE: std::ffi::c_int = 14;
        const MADV_NOHUGEPAGE: std::ffi::c_int = 15;
        let page = page_size();
        let start = mem.as_ptr() as usize;
        let first = start.next_multiple_of(page);
        let end = (start + std::mem::size_of_val(mem)) / page * page;
        if end <= first {
            return false;
        }
        let advice = if on { MADV_HUGEPAGE } else { MADV_NOHUGEPAGE };
        // SAFETY: [first, end) is whole pages inside `mem`, which this
        // process owns. These two advices change only the size of the
        // pages Linux maps there, never what the memory holds.
        let rc = unsafe { madvise(first as *mut _, end - first, advice) };
        rc == 0
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (mem, on);
        false
    }
}

/// How many bytes of this process's memory Linux has mapped with huge
/// pages right now (`AnonHugePages` in /proc/self/smaps_rollup), or None
/// where there is no such file.
pub fn huge_page_bytes() -> Option<u64> {
    let t = std::fs::read_to_string("/proc/self/smaps_rollup").ok()?;
    let line = t.lines().find(|l| l.starts_with("AnonHugePages:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024)
}

/// The CPU time this process has used so far, all its threads together,
/// in nanoseconds: the time its threads ran its own code (user time) plus
/// the time the kernel ran on their behalf (system time), from POSIX's
/// `getrusage`, the same on macOS and Linux. Counted in microseconds.
pub fn cpu_time_ns() -> Option<u64> {
    unsafe extern "C" {
        fn getrusage(who: std::ffi::c_int, usage: *mut i64) -> std::ffi::c_int;
    }
    // struct rusage is 144 bytes on 64-bit macOS and Linux: two struct
    // timeval (user, then system time), 16 bytes each, then 14 longs.
    // A timeval is the seconds (8 bytes), then the microseconds: 8 bytes
    // on Linux, 4 and 4 bytes of padding on macOS. On a little-endian
    // machine (arm64, x86-64) the low 4 bytes hold them on both.
    let mut w = [0i64; 18];
    // SAFETY: RUSAGE_SELF is 0 on both systems; getrusage writes 144
    // bytes into the buffer, which holds 18 × 8 = 144 and outlives the
    // call.
    let rc = unsafe { getrusage(0, w.as_mut_ptr()) };
    if rc != 0 || cfg!(target_endian = "big") {
        return None;
    }
    let us = |sec: i64, usec: i64| sec as u64 * 1_000_000 + usec as u32 as u64;
    Some((us(w[0], w[1]) + us(w[2], w[3])) * 1_000)
}

#[cfg(target_os = "macos")]
pub mod mac {
    use std::ffi::{c_int, c_void};

    unsafe extern "C" {
        fn getpid() -> c_int;
        fn proc_pid_rusage(
            pid: c_int,
            flavor: c_int,
            buffer: *mut c_void,
        ) -> c_int;
        fn pthread_set_qos_class_self_np(qos: u32, relpri: c_int) -> c_int;
    }

    /// RUSAGE_INFO_V6 in <sys/resource.h>.
    const RUSAGE_INFO_V6: c_int = 6;
    /// QOS_CLASS_USER_INTERACTIVE in <sys/qos.h>.
    pub const QOS_CLASS_USER_INTERACTIVE: u32 = 0x21;
    /// QOS_CLASS_BACKGROUND in <sys/qos.h>.
    pub const QOS_CLASS_BACKGROUND: u32 = 0x09;

    // struct rusage_info_v6 is 16 bytes of uuid and then u64 fields only,
    // so it can be read as u64 words. The words brisk uses, counted from
    // the start of the struct (the uuid is words 0 and 1):
    const RI_INSTRUCTIONS: usize = 31;
    const RI_CYCLES: usize = 32;
    const RI_PINSTRUCTIONS: usize = 40;
    const RI_PCYCLES: usize = 41;
    /// The struct is 51 words plus 9 reserved; 64 leaves room.
    const WORDS: usize = 64;

    /// The process's counts so far: (instructions, cycles, P-core
    /// instructions, P-core cycles), or None if the call failed.
    pub fn rusage_counts() -> Option<(u64, u64, u64, u64)> {
        let mut buf = [0u64; WORDS];
        // SAFETY: getpid has no preconditions. proc_pid_rusage writes at
        // most sizeof(struct rusage_info_v6) = 480 bytes into the buffer,
        // which holds 512 and lives until the call returns.
        let rc = unsafe {
            proc_pid_rusage(
                getpid(),
                RUSAGE_INFO_V6,
                buf.as_mut_ptr().cast::<c_void>(),
            )
        };
        if rc != 0 {
            return None;
        }
        Some((
            buf[RI_INSTRUCTIONS],
            buf[RI_CYCLES],
            buf[RI_PINSTRUCTIONS],
            buf[RI_PCYCLES],
        ))
    }

    /// Ask for the calling thread to be scheduled as user-interactive work
    /// (the P cores, when they are free). true if the call succeeded.
    pub fn set_qos_user_interactive() -> bool {
        // SAFETY: the function only changes the calling thread's QoS class;
        // both arguments are plain integers in their documented range.
        unsafe {
            pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE, 0) == 0
        }
    }

    /// Ask for the calling thread to be scheduled as background work (the
    /// E cores). true if the call succeeded.
    pub fn set_qos_background() -> bool {
        // SAFETY: as above: the calling thread's QoS class, plain integers.
        unsafe { pthread_set_qos_class_self_np(QOS_CLASS_BACKGROUND, 0) == 0 }
    }
}

#[cfg(target_os = "linux")]
pub mod linux {
    use std::ffi::{c_int, c_long, c_ulong};
    use std::fs::File;
    use std::io::Read;
    use std::os::fd::{AsRawFd, FromRawFd};

    unsafe extern "C" {
        fn syscall(number: c_long, ...) -> c_long;
        fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
    }

    #[cfg(target_arch = "x86_64")]
    const SYS_PERF_EVENT_OPEN: c_long = 298;
    #[cfg(any(target_arch = "aarch64", target_arch = "riscv64"))]
    const SYS_PERF_EVENT_OPEN: c_long = 241;

    const PERF_TYPE_HARDWARE: u64 = 0;
    pub const PERF_COUNT_HW_CPU_CYCLES: u64 = 0;
    pub const PERF_COUNT_HW_INSTRUCTIONS: u64 = 1;
    const PERF_FLAG_FD_CLOEXEC: c_ulong = 8;
    const PERF_EVENT_IOC_ENABLE: c_ulong = 0x2400;
    const PERF_EVENT_IOC_DISABLE: c_ulong = 0x2401;
    const PERF_EVENT_IOC_RESET: c_ulong = 0x2403;
    // struct perf_event_attr, as u64 words (PERF_ATTR_SIZE_VER7 = 128
    // bytes): word 0 is `type` (low half) and `size` (high half), word 1
    // `config`, word 5 the bit flags.
    const ATTR_WORDS: usize = 16;
    const FLAG_DISABLED: u64 = 1 << 0;
    const FLAG_INHERIT: u64 = 1 << 1;
    const FLAG_EXCLUDE_KERNEL: u64 = 1 << 5;
    const FLAG_EXCLUDE_HV: u64 = 1 << 6;

    /// One hardware counter of this process (user space only), and of the
    /// threads it starts while the counter runs.
    pub struct Counter {
        file: File,
    }

    impl Counter {
        /// Open a counter for `config` (PERF_COUNT_HW_*), stopped. The
        /// error is the operating system's (EACCES when
        /// kernel.perf_event_paranoid forbids it, ENOENT or EOPNOTSUPP
        /// when the machine has no such counter, as in most VMs).
        #[cfg(any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "riscv64"
        ))]
        pub fn open(config: u64) -> std::io::Result<Counter> {
            let mut attr = [0u64; ATTR_WORDS];
            attr[0] = PERF_TYPE_HARDWARE | ((ATTR_WORDS as u64 * 8) << 32);
            attr[1] = config;
            attr[5] = FLAG_DISABLED
                | FLAG_INHERIT
                | FLAG_EXCLUDE_KERNEL
                | FLAG_EXCLUDE_HV;
            // SAFETY: perf_event_open reads `size` (128) bytes of attr,
            // which is 128 bytes long and outlives the call; pid 0 and cpu
            // -1 mean "this process, any CPU"; group -1 means no group.
            let fd = unsafe {
                syscall(
                    SYS_PERF_EVENT_OPEN,
                    attr.as_ptr(),
                    0 as c_int,
                    -1 as c_int,
                    -1 as c_int,
                    PERF_FLAG_FD_CLOEXEC,
                )
            };
            if fd < 0 {
                return Err(std::io::Error::last_os_error());
            }
            // SAFETY: fd is a new descriptor that nothing else owns; the
            // File closes it when dropped.
            let file = unsafe { File::from_raw_fd(fd as c_int) };
            Ok(Counter { file })
        }

        #[cfg(not(any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "riscv64"
        )))]
        pub fn open(_config: u64) -> std::io::Result<Counter> {
            Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
        }

        fn ctl(&self, request: c_ulong) {
            // SAFETY: the descriptor is open (self owns it); the three
            // perf ioctls used here take no argument.
            unsafe {
                ioctl(self.file.as_raw_fd(), request, 0 as c_ulong);
            }
        }

        /// Zero the counter and start it.
        pub fn start(&self) {
            self.ctl(PERF_EVENT_IOC_RESET);
            self.ctl(PERF_EVENT_IOC_ENABLE);
        }

        /// Stop the counter and read it.
        pub fn stop(&mut self) -> Option<u64> {
            self.ctl(PERF_EVENT_IOC_DISABLE);
            let mut b = [0u8; 8];
            self.file.read_exact(&mut b).ok()?;
            Some(u64::from_ne_bytes(b))
        }
    }

    /// kernel.perf_event_paranoid, for the "counters unavailable" message.
    pub fn paranoid() -> Option<i32> {
        std::fs::read_to_string("/proc/sys/kernel/perf_event_paranoid")
            .ok()?
            .trim()
            .parse()
            .ok()
    }
}
