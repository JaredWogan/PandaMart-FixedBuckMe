//! Warn outside DllMain, even if the shop never gets a script tick.
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::Once;

use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{
    GetModuleFileNameW, GetModuleHandleExW, GetModuleHandleW, GetProcAddress,
};
use windows_sys::Win32::System::ProcessStatus::EnumProcessModules;
use windows_sys::Win32::System::Threading::GetCurrentProcess;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_TOPMOST, MessageBoxW,
};
use windows_sys::core::{s, w};

fn is_vicehook(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case("ViceHook.dll"))
}

fn standalone() -> Option<(PathBuf, usize)> {
    // The common case needs no enumeration. A positive basename lookup alone
    // is ambiguous: VISE can load a second DLL with exactly the same name.
    // SAFETY: static terminated name, borrowed handle used only for a null check.
    if unsafe { GetModuleHandleW(w!("ViceHook.dll")) }.is_null() {
        return None;
    }
    // SAFETY: pseudo-handle for our own process.
    let process = unsafe { GetCurrentProcess() };
    let mut modules = vec![null_mut(); 256];
    loop {
        let mut needed = 0;
        let bytes = std::mem::size_of_val(modules.as_slice()) as u32;
        // SAFETY: the buffer holds exactly 'bytes' bytes of module handles.
        if unsafe { EnumProcessModules(process, modules.as_mut_ptr(), bytes, &mut needed) } == 0 {
            return None;
        }
        let count = needed as usize / std::mem::size_of::<HMODULE>();
        if count <= modules.len() {
            modules.truncate(count);
            break;
        }
        modules.resize(count, null_mut());
    }

    let mut file = vec![0u16; 32_768];
    for module in modules {
        // SAFETY: Windows validates the handle and writes into our wide buffer.
        let n =
            unsafe { GetModuleFileNameW(module, file.as_mut_ptr(), file.len() as u32) } as usize;
        if n == 0 || n >= file.len() {
            continue;
        }
        let path = PathBuf::from(String::from_utf16_lossy(&file[..n]));
        if !is_vicehook(&path) {
            continue;
        }
        // Hold this exact loaded copy while checking VISE's bridge entry point.
        // Never load a DLL from disk or call code from the other mod.
        let mut held = null_mut();
        // SAFETY: the complete path fits, including the terminating NUL.
        if unsafe { GetModuleHandleExW(0, file.as_ptr(), &mut held) } == 0 {
            continue;
        }
        // SAFETY: check only for the export, then balance our extra reference.
        let bridge = unsafe {
            let found = GetProcAddress(held, s!("vise_compat_vicehook_init")).is_some();
            FreeLibrary(held);
            found
        };
        if !bridge {
            return Some((path, module as usize));
        }
    }
    None
}

const FIX: &str = "Close the game. In VODKA's Mods tab, disable only this copy of ViceHook.dll. Restart the game.\n\nIf you use VISE, keep its ViceHook compatibility bridge enabled.";

// The loader owns the module for the lifetime of the game; do not load a new DLL.
pub(super) fn standalone_module() -> Option<usize> {
    standalone().map(|(_, module)| module)
}

pub(super) fn warn_if_loaded() {
    static WARNED: Once = Once::new();
    if WARNED.is_completed() {
        return;
    }
    let Some((path, _)) = standalone() else { return };
    WARNED.call_once(|| {
        tracing::warn!("PandaMart is incompatible with standalone ViceHook.dll ({}). {FIX}", path.display());
        // A player can dismiss the dialog at any time without blocking startup.
        if let Err(e) = std::thread::Builder::new().name("PandaMart warning".into()).spawn(move || {
            let text: Vec<u16> = format!(
                "PandaMart is incompatible with standalone ViceHook.dll. The phone app may not open.\n\n{}\n\n{FIX}",
                path.display()
            ).encode_utf16().chain(Some(0)).collect();
            // SAFETY: both strings are terminated and live for the whole call.
            let result = unsafe {
                MessageBoxW(null_mut(), text.as_ptr(), w!("PandaMart - ViceHook conflict"),
                    MB_OK | MB_ICONWARNING | MB_SETFOREGROUND | MB_TOPMOST)
            };
            if result == 0 {
                tracing::warn!("PandaMart could not display the ViceHook warning: {}", std::io::Error::last_os_error());
            }
        }) {
            tracing::warn!("PandaMart could not start the ViceHook warning: {e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vicehook_matches_only_the_exact_module_name() {
        assert!(is_vicehook(Path::new(r"D:\custom mods\vIcEhOoK.DlL")));
        for other in [
            "ViceHook.dll.off",
            "old-ViceHook.dll",
            "ViceHook.asi",
            "vise_core.dll",
            "ViceHook.dll/other.dll",
        ] {
            assert!(!is_vicehook(Path::new(other)), "{other}");
        }
    }
}
