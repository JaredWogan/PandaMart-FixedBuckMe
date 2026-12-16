//! The Linux side: a native mod of PengVIn has no Windows API under it and
//! places its hooks through its host.

use std::sync::atomic::AtomicUsize;

use crate::DetourError;

/// PengVIn's host, for the whole mod.
pub mod host {
    use std::sync::{Mutex, OnceLock};

    use pengvin_mod::{Host, LogLevel};

    static HOST: OnceLock<Host> = OnceLock::new();

    pub fn set(host: Host) {
        let _ = HOST.set(host);
    }

    /// None in the tests, which run without one.
    pub fn get() -> Option<Host> {
        HOST.get().copied()
    }

    /// What [`write`] changed: the address, the bytes before and after.
    type Change = (usize, Vec<u8>, Vec<u8>);
    static WRITTEN: Mutex<Vec<Change>> = Mutex::new(Vec::new());

    fn live(at: usize, old: &[u8], new: &[u8]) -> bool {
        // SAFETY: the host writes only where `old` is found.
        get().is_some_and(|h| unsafe { h.memory_ext().patch_live(at, Some(old), new) })
    }

    /// Replaces `old` at `at` with `new` (the same length) until [`restore`].
    pub fn write(at: usize, old: &[u8], new: &[u8]) -> bool {
        if !live(at, old, new) {
            return false;
        }
        WRITTEN.lock().unwrap_or_else(|e| e.into_inner()).push((at, old.to_vec(), new.to_vec()));
        true
    }

    /// Puts back what [`write`] changed, last first (the host takes its own
    /// detours back). Bytes someone else changed since are left.
    pub fn restore() {
        while let Some((at, old, new)) = { WRITTEN.lock().unwrap_or_else(|e| e.into_inner()).pop() } {
            if !live(at, &new, &old)
                && let Some(h) = get()
            {
                h.log(LogLevel::Warn, &format!("the {} bytes at {at:#x} were changed by others and stay", old.len()));
            }
        }
    }
}

/// The few Windows calls the mod's files make, under their own names.
#[allow(non_snake_case)]
pub mod win {
    use std::ffi::{c_char, c_ulong, c_void};
    use std::sync::OnceLock;

    #[repr(C)]
    struct IoVec {
        base: *mut c_void,
        len: usize,
    }

    unsafe extern "C" {
        fn getpid() -> i32;
        fn process_vm_readv(pid: i32, local: *const IoVec, locals: c_ulong, remote: *const IoVec, remotes: c_ulong, flags: c_ulong) -> isize;
    }

    pub fn GetCurrentProcess() -> isize {
        -1
    }

    /// Reads this process's memory: 1 when all `len` bytes were read. An
    /// unreadable page fails the call, it does not fault. The host reads it:
    /// much of the title's heap is mapped by the graphics driver, which
    /// `process_vm_readv` refuses (that one is for the tests, without a host).
    ///
    /// # Safety
    /// `to` takes `len` bytes; `read` takes the count.
    pub unsafe fn ReadProcessMemory(_process: isize, at: usize, to: *mut u8, len: usize, read: *mut usize) -> i32 {
        // SAFETY: by contract.
        let into = unsafe { std::slice::from_raw_parts_mut(to, len) };
        if let Some(ok) = super::host::get().map(|h| h.memory().read(at, into)) {
            // SAFETY: by contract.
            unsafe { read.write(if ok { len } else { 0 }) };
            return i32::from(ok);
        }
        static PID: OnceLock<i32> = OnceLock::new();
        // SAFETY: no arguments.
        let pid = *PID.get_or_init(|| unsafe { getpid() });
        let (local, remote) = (IoVec { base: to.cast(), len }, IoVec { base: at as *mut c_void, len });
        // SAFETY: one range each; the kernel checks the remote one.
        let got = unsafe { process_vm_readv(pid, &local, 1, &remote, 1, 0) }.max(0) as usize;
        // SAFETY: by contract.
        unsafe { read.write(got) };
        i32::from(got == len)
    }

    /// Whether the `len` bytes at `at` can be read.
    pub fn readable(at: usize, len: usize) -> bool {
        if at < 0x1_0000 || at >> 47 != 0 {
            return false;
        }
        let mut page = [0u8; 4096];
        let (mut from, end) = (at, at.saturating_add(len));
        while from < end {
            let n = (end - from).min(page.len());
            let mut got = 0;
            // SAFETY: at most the buffer's length.
            if unsafe { ReadProcessMemory(-1, from, page.as_mut_ptr(), n, &mut got) } == 0 {
                return false;
            }
            from += n;
        }
        true
    }

    /// Whether the calling thread is one of the title's own.
    pub fn title_thread() -> bool {
        super::host::get().is_some_and(|h| h.memory().title_tls_block() != 0)
    }

    // memscan.rs, a test tool: no regions, no writes.

    /// # Safety
    /// None needed: it answers nothing.
    pub unsafe fn WriteProcessMemory(_process: isize, _at: usize, _from: *const u8, _len: usize, _written: *mut usize) -> i32 {
        0
    }

    /// # Safety
    /// None needed: it answers nothing.
    pub unsafe fn VirtualQuery<T>(_at: usize, _info: *mut T, _len: usize) -> usize {
        0
    }

    /// # Safety
    /// None needed: the caller's zeros stay.
    pub unsafe fn GetCurrentThreadStackLimits(_low: *mut usize, _high: *mut usize) {}

    // VISE is a Windows plugin: never loaded here.

    /// # Safety
    /// None needed: it answers nothing.
    pub unsafe fn GetModuleHandleW(_name: *const u16) -> *mut c_void {
        std::ptr::null_mut()
    }

    /// # Safety
    /// None needed: it answers nothing.
    pub unsafe fn GetModuleHandleExA(_flags: u32, _name: *const c_char, _out: *mut usize) -> i32 {
        0
    }

    /// # Safety
    /// None needed: it answers nothing.
    pub unsafe fn GetProcAddress(_module: usize, _name: *const c_char) -> *const c_void {
        std::ptr::null()
    }

    /// # Safety
    /// None needed: it answers nothing.
    pub unsafe fn FreeLibrary(_module: usize) -> i32 {
        0
    }
}

/// Detours the `len` first bytes at `target`; `original` gets the trampoline
/// before a call can reach `hook`.
///
/// # Safety
/// `len` readable bytes of whole instructions; `hook` takes their place.
pub(crate) unsafe fn detour(target: usize, len: usize, hook: usize, original: &AtomicUsize) -> Result<(), DetourError> {
    // SAFETY: by contract.
    let first = unsafe { std::slice::from_raw_parts(target as *const u8, len) }.to_vec();
    // SAFETY: by contract.
    let placed = host::get().is_some_and(|h| unsafe { h.hooks().install_detour_into(target, Some(&first), hook, original) });
    if placed { Ok(()) } else { Err(DetourError::Refused(target)) }
}

/// The game's script call sent through `stub` (27 bytes, shoprooms.rs).
///
/// # Safety
/// As on Windows: the site was checked and the stub has its ABI.
pub unsafe fn call_stub(target: usize, old: &[u8], stub: &[u8]) -> Result<(), DetourError> {
    if target == 0 || old != [0xc5, 0xf8, 0x77, 0x41, 0xff, 0xd7] || stub.len() != 27 {
        return Err(DetourError::OtherCode(target));
    }
    // SAFETY: by contract the code is valid.
    let adapter = host::get().and_then(|h| unsafe { h.hooks().alloc_near_stub(stub) }).ok_or(DetourError::NoRoom(target))?;
    let distance = i32::try_from(adapter as i64 - (target as i64 + 5)).map_err(|_| DetourError::NoRoom(target))?;
    let mut call = [0x90; 6];
    call[0] = 0xe8;
    call[1..5].copy_from_slice(&distance.to_le_bytes());
    // SAFETY: by contract.
    unsafe { patch(target, old, &call) }
}

/// Replaces `old` at `target` with `new` (the same length or shorter).
///
/// # Safety
/// `target` is code of the mapped title and `new` is valid there.
pub unsafe fn patch(target: usize, old: &[u8], new: &[u8]) -> Result<(), DetourError> {
    if new.len() > old.len() {
        return Err(DetourError::Mismatch(target));
    }
    let mut whole = old.to_vec();
    whole[..new.len()].copy_from_slice(new);
    if host::write(target, old, &whole) { Ok(()) } else { Err(DetourError::Mismatch(target)) }
}
