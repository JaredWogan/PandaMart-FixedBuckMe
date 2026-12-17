//! Optional native VISE Game UI v1, on PandaMart's existing script tick.
//! VISE v0.5.2 and v0.6.0 publish the same C ABI through phone_app_poll.
//! The caller supplies its prefix size and releases apps on a script tick.
//! No Luau script, plugin registration or private VISE state is needed.
//! <https://github.com/letilav0/VISE/blob/v0.5.2/core/include/vise/core_runtime.h#L80-L91>
//! <https://github.com/letilav0/VISE/blob/v0.6.0/core/include/vise/game_ui.hpp>

use larp_hle::settings::shop::{self as menu, Screen};
use std::ffi::{c_char, c_void};
use std::sync::{Mutex, OnceLock};

const OK: i32 = 0;
const UNSUPPORTED: i32 = 3;
const NOT_FOUND: i32 = 6;
const UNAVAILABLE: i32 = 7;
// Stock app_icon_crypto. A real picture key is required even though
// phonegrid overlays PandaMart's own artwork on the visible slot.
const ICON: u64 = 0x59f8_0cd8_5776_d231;
type Add = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, u64, *mut u32) -> i32;
type Remove = unsafe extern "C" fn(*mut c_void, u32) -> i32;
type IsOpen = unsafe extern "C" fn(*mut c_void, *mut i32) -> i32;
type Poll = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;
type PictureRgba =
    unsafe extern "C" fn(*mut c_void, *const c_char, u32, u32, *const u8, usize, *mut u64) -> i32;

const BASE_API_SIZE: usize = std::mem::offset_of!(GameUi, mission_through_phone_messages);

// The getter returns a size-tagged prefix. Slots before phone_app_poll
// are stable in v1. Keep unused function pointers opaque.
#[repr(C)]
#[derive(Default)]
struct GameUi {
    size: u32,
    version: u32,
    available: u32,
    reserved: u32,
    ctx: *mut c_void,
    status_through_page_poll: [usize; 15],
    add: Option<Add>,
    remove: Option<Remove>,
    reminders_through_texture_release: [usize; 22],
    is_open: Option<IsOpen>,
    rect_through_contact_poll: [usize; 5],
    poll: Option<Poll>,
    mission_through_phone_messages: [usize; 25],
    picture_rgba: Option<PictureRgba>,
}

impl GameUi {
    fn supported(&self) -> bool {
        self.size as usize >= BASE_API_SIZE
            && self.version == 1
            && self.available != 0
            && !self.ctx.is_null()
            && self.add.is_some()
            && self.remove.is_some()
            && self.is_open.is_some()
            && self.poll.is_some()
    }

    fn upload_panda_icon(&self) -> Option<u64> {
        if (self.size as usize) < size_of::<Self>() {
            return None;
        }
        let upload = self.picture_rgba?;
        let pixels = render_panda_icon_rgba(128);
        let mut key = 0u64;
        // SAFETY: valid ctx, NUL-terminated name, tight 128x128 RGBA8 buffer, writable key.
        let st = unsafe {
            upload(
                self.ctx,
                c"pandamart_icon".as_ptr(),
                128,
                128,
                pixels.as_ptr(),
                pixels.len(),
                &mut key,
            )
        };
        (st == OK && key != 0).then_some(key)
    }
}

/// Renders PandaMart's round green panda face icon as tight RGBA8 (transparent outside circle),
/// matching `larp-gpu::phonescreen::page::panda`.
fn render_panda_icon_rgba(size: u32) -> Vec<u8> {
    const BG: u32 = 0x3f_ae_6a;
    const BLACK: u32 = 0x1c_1c_1e;
    const WHITE: u32 = 0xf8_f8_f6;
    let ell = |x: f32, y: f32, ex: f32, ey: f32, rx: f32, ry: f32, turn: f32| {
        let (s, c) = turn.to_radians().sin_cos();
        let (dx, dy) = (x - ex, y - ey);
        let (a, b) = (dx * c + dy * s, -dx * s + dy * c);
        (a / rx) * (a / rx) + (b / ry) * (b / ry) <= 1.0
    };
    let shade = |u: f32, v: f32| -> Option<u32> {
        if u * u + v * v > 1.0 {
            return None;
        }
        let au = u.abs();
        if ell(u, v, 0.0, 0.25, 0.105, 0.075, 0.0) {
            return Some(BLACK);
        }
        if ell(au, v, 0.215, -0.02, 0.05, 0.05, 0.0) {
            return Some(WHITE);
        }
        if ell(au, v, 0.235, 0.01, 0.15, 0.205, 32.0) {
            return Some(BLACK);
        }
        if ell(u, v, 0.0, 0.1, 0.66, 0.57, 0.0) {
            return Some(WHITE);
        }
        if ell(au, v, 0.5, -0.45, 0.24, 0.24, 0.0) {
            return Some(BLACK);
        }
        Some(BG)
    };
    let mut out = vec![0u8; (size * size * 4) as usize];
    let c = size as f32 * 0.5;
    let r = size as f32 * 0.46;
    const S: usize = 4;
    for y in 0..size {
        for x in 0..size {
            let (mut acc, mut n) = ([0f32; 3], 0usize);
            for sy in 0..S {
                for sx in 0..S {
                    let fx = x as f32 + (sx as f32 + 0.5) / S as f32;
                    let fy = y as f32 + (sy as f32 + 0.5) / S as f32;
                    if let Some(col) = shade((fx - c) / r, (fy - c) / r) {
                        acc[0] += (col >> 16 & 0xff) as f32;
                        acc[1] += (col >> 8 & 0xff) as f32;
                        acc[2] += (col & 0xff) as f32;
                        n += 1;
                    }
                }
            }
            if n == 0 {
                continue;
            }
            let off = ((y * size + x) * 4) as usize;
            out[off] = (acc[0] / n as f32).round() as u8;
            out[off + 1] = (acc[1] / n as f32).round() as u8;
            out[off + 2] = (acc[2] / n as f32).round() as u8;
            out[off + 3] = ((n as f32 / (S * S) as f32) * 255.0).round() as u8;
        }
    }
    out
}

#[cfg(target_os = "linux")]
use larp_loader::win::{FreeLibrary, GetModuleHandleExA, GetProcAddress};
#[cfg(windows)]
unsafe extern "system" {
    fn GetModuleHandleExA(flags: u32, name: *const c_char, out: *mut usize) -> i32;
    fn GetProcAddress(module: usize, name: *const c_char) -> *const c_void;
    fn FreeLibrary(module: usize) -> i32;
}

struct Module(usize);

// vise_core_status_info_t (core_runtime.h). The counter restarts with
// the runtime even when the DLL is reloaded at the same address.
#[repr(C)]
#[derive(Default)]
struct CoreStatus {
    size: u32,
    state: i32,
    loaded_plugins: u32,
    failed_plugins: u32,
    image: u64,
    ticks: u64,
    watch: u32,
    reserved: u32,
}

impl Drop for Module {
    fn drop(&mut self) {
        // SAFETY: balance only our own GetModuleHandleExA reference.
        unsafe {
            FreeLibrary(self.0);
        }
    }
}

// Never load a DLL or retain function pointers across a core reload.
fn with_api<T>(use_api: impl FnOnce(&GameUi, u64) -> T) -> Option<T> {
    let mut module = 0;
    // SAFETY: static NUL-terminated module name and a writable handle.
    if unsafe { GetModuleHandleExA(0, c"vise_core.dll".as_ptr(), &mut module) } == 0 {
        return None;
    }
    let module = Module(module);
    // SAFETY: this reference keeps the loaded module alive through use_api.
    let address = unsafe { GetProcAddress(module.0, c"vise_core_get_gameui_api".as_ptr()) };
    // SAFETY: same loaded core and bounded caller-owned status buffer.
    let status_fn = unsafe { GetProcAddress(module.0, c"vise_core_get_status".as_ptr()) };
    if address.is_null() || status_fn.is_null() {
        return None;
    }
    type Status = unsafe extern "C" fn(*mut CoreStatus) -> i32;
    let mut status = CoreStatus {
        size: size_of::<CoreStatus>() as u32,
        ..CoreStatus::default()
    };
    // SAFETY: public VISE status getter. Do not use a table from a
    // stopped core, even if its backing storage still exists.
    if unsafe { std::mem::transmute::<*const c_void, Status>(status_fn)(&mut status) } != 1
        || status.size < 32
        || status.state != 2
    {
        return None;
    }
    type GetApi = unsafe extern "C" fn(*mut GameUi, u32) -> i32;
    let mut api = GameUi::default();
    // SAFETY: public VISE getter, limited to the initialized v1 prefix.
    let copied = unsafe {
        std::mem::transmute::<*const c_void, GetApi>(address)(&mut api, size_of::<GameUi>() as u32)
    };
    (copied == 1 && api.supported()).then(|| use_api(&api, status.ticks))
}

#[derive(Default)]
struct Session {
    observer: bool,
    id: Option<u32>,
    home: bool,
    next: u64,
    retiring: bool,
    core: Option<(usize, u64)>,
    suspended: bool,
    /// The phone's screen as the shop's hook last saw it.
    observed: Screen,
    /// A launch VISE reported that the shop's hook has not taken yet.
    launch: Option<u32>,
    /// The last refusal of the app, logged once.
    refused: Option<i32>,
}

impl Session {
    fn ask(&mut self, now: u64) {
        if now < self.next {
            return;
        }
        let launch = with_api(|api, ticks| {
            self.observe_core(api, ticks);
            self.pump(api, now, crate::modsave::ready(), self.observed)
        });
        if launch.is_none() {
            // Older VISE builds have no export. Keep their existing observer
            // and direct grid fill. Never poll an old id in a reloaded core.
            self.suspend();
            self.next = now + 1_000;
        }
        self.launch = launch.flatten().or(self.launch.filter(|&id| self.home && self.id == Some(id)));
        menu::set_vise_app(self.display_id());
    }

    /// The screen for the menu, and a launch once.
    fn hand_on(&mut self) -> (Screen, Option<u32>) {
        (self.screen(self.observed), self.launch.take())
    }

    fn suspend(&mut self) {
        // A getter gap does not prove the old tile was removed. Keep
        // manual fills disabled while forgetting all callable identities.
        self.suspended |= self.id.take().is_some();
        self.core = None;
        self.retiring = false;
        self.home = false;
    }

    fn observe_core(&mut self, api: &GameUi, ticks: u64) {
        let context = api.ctx as usize;
        if self
            .core
            .is_some_and(|(old, last)| old != context || ticks < last)
        {
            self.suspend();
        }
        self.core = Some((context, ticks));
    }

    fn display_id(&self) -> Option<u32> {
        // Outside VISE's synthetic app range. This placeholder suppresses
        // the legacy fill and is never passed to poll/remove or launched.
        self.id.or(self.suspended.then_some(u32::MAX))
    }

    fn screen(&self, observed: Screen) -> Screen {
        if self.id.is_none() {
            observed
        } else if self.observer {
            // While VISE's Apps folder or another overlay is up on the phone home screen,
            // observed can age out to Away even though VISE reports home is still open.
            if self.home && observed == Screen::Away {
                Screen::Home
            } else {
                observed
            }
        } else if self.home {
            Screen::Home
        } else {
            Screen::Away
        }
    }

    fn retire(&mut self, api: &GameUi, id: u32) {
        // SAFETY: script-thread release of our own registration.
        let status = unsafe { api.remove.unwrap()(api.ctx, id) };
        self.retiring = !matches!(status, OK | NOT_FOUND);
        if !self.retiring {
            self.id = None;
        }
    }

    // The core can publish the table before all phone hooks are ready.
    // A queued id is a live registration even when add says unavailable.
    fn pump(&mut self, api: &GameUi, now: u64, ready: bool, observed: Screen) -> Option<u32> {
        self.next = now + 250;
        if let Some(id) = self.id {
            if !ready || self.retiring {
                self.retire(api, id);
                self.home = false;
                return None;
            }
        }
        let mut open = 0;
        // SAFETY: checked table and context on the game's script thread.
        if !ready || unsafe { api.is_open.unwrap()(api.ctx, &mut open) } != OK {
            self.home = false;
            return None;
        }
        self.home = open != 0;
        let id = if let Some(id) = self.id {
            id
        } else {
            // Do not take over a fill in which the legacy tile already landed.
            if self.home || observed != Screen::Away {
                return None;
            }
            let icon_key = api.upload_panda_icon().unwrap_or(ICON);
            let mut id = 0;
            // SAFETY: static UTF-8 names, valid picture key and output.
            let status = unsafe {
                api.add.unwrap()(
                    api.ctx,
                    c"pandamart.phone".as_ptr(),
                    c"PandaMart".as_ptr(),
                    icon_key,
                    &mut id,
                )
            };
            if id == 0 || !matches!(status, OK | UNAVAILABLE) {
                self.next = now + if status == UNAVAILABLE { 500 } else { 5_000 };
                if self.refused.replace(status) != Some(status) {
                    tracing::warn!("phone grid: VISE did not take PandaMart (status {status}), trying again");
                }
                return None;
            }
            self.id = Some(id);
            self.suspended = false;
            self.refused = None;
            tracing::info!("phone grid: VISE registered PandaMart id {id:#x}, status {status}");
            id
        };
        self.next = now + 16;
        let mut opened = 0;
        // SAFETY: the poll is for our id only. Consume even a stale event
        // while closed so it cannot reopen PandaMart on a later visit.
        match unsafe { api.poll.unwrap()(api.ctx, id, &mut opened) } {
            OK if self.screen(observed) == Screen::Home && opened == id => Some(id),
            NOT_FOUND => {
                self.id = None;
                self.next = now + 250;
                None
            }
            UNSUPPORTED => {
                // A core may have grid writes but no launch events. Only
                // resume the legacy tile after the owned id is gone.
                self.retire(api, id);
                self.next = now + 5_000;
                tracing::warn!(
                    "phone grid: VISE launch events unavailable, retiring PandaMart id {id:#x}"
                );
                None
            }
            _ => None,
        }
    }
}

static SESSION: OnceLock<Mutex<Session>> = OnceLock::new();

pub(super) fn enable(observer: bool) {
    SESSION.get_or_init(|| {
        Mutex::new(Session {
            observer,
            ..Session::default()
        })
    });
}

pub(super) fn tick(now: u64, observed: Screen) -> (Screen, Option<u32>) {
    let Some(session) = SESSION.get() else {
        return (observed, None);
    };
    let Ok(mut session) = session.try_lock() else {
        return (menu::screen(), None);
    };
    session.observed = observed;
    // On Linux VISE refuses calls from the title's own scripts: host_tick
    // makes them, and this hands on what came of them.
    if cfg!(windows) {
        session.ask(now);
    }
    session.hand_on()
}

/// VISE's part of [`tick`], inside PengVIn's tick of its mods.
#[cfg(target_os = "linux")]
pub(super) fn host_tick(now: u64) {
    if let Some(Ok(mut session)) = SESSION.get().map(|s| s.try_lock()) {
        session.ask(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: u32 = 0x4c41_5003;

    #[derive(Default)]
    struct Host {
        home: bool,
        replacement: Option<u32>,
        add_status: i32,
        adds: usize,
        polled: u32,
        result: u32,
        poll_status: i32,
        removed: u32,
        remove_status: i32,
    }

    // The mock host and its output cells remain live during each call.
    unsafe extern "C" fn add(
        ctx: *mut c_void,
        _: *const c_char,
        _: *const c_char,
        icon: u64,
        id: *mut u32,
    ) -> i32 {
        let h = unsafe { &mut *ctx.cast::<Host>() };
        h.adds += 1;
        if icon != 0 && matches!(h.add_status, OK | UNAVAILABLE) {
            unsafe { *id = h.replacement.unwrap_or(ID) };
        }
        h.add_status
    }

    unsafe extern "C" fn remove(ctx: *mut c_void, id: u32) -> i32 {
        let h = unsafe { &mut *ctx.cast::<Host>() };
        h.removed = id;
        h.remove_status
    }

    unsafe extern "C" fn is_open(ctx: *mut c_void, result: *mut i32) -> i32 {
        unsafe { *result = i32::from((*ctx.cast::<Host>()).home) };
        OK
    }

    unsafe extern "C" fn poll(ctx: *mut c_void, id: u32, result: *mut u32) -> i32 {
        let h = unsafe { &mut *ctx.cast::<Host>() };
        h.polled = id;
        unsafe { *result = std::mem::take(&mut h.result) };
        h.poll_status
    }

    fn table(host: &mut Host) -> GameUi {
        GameUi {
            size: size_of::<GameUi>() as u32,
            version: 1,
            available: 1,
            ctx: std::ptr::from_mut(host).cast(),
            add: Some(add),
            remove: Some(remove),
            is_open: Some(is_open),
            poll: Some(poll),
            ..GameUi::default()
        }
    }

    #[test]
    fn gameui_prefix_matches_win64_v1_and_rejects_partial_tables() {
        use std::mem::offset_of;
        assert_eq!(offset_of!(CoreStatus, ticks), 24);
        assert_eq!(size_of::<CoreStatus>(), 40);
        assert_eq!(offset_of!(GameUi, ctx), 16);
        assert_eq!(offset_of!(GameUi, add), 144);
        assert_eq!(offset_of!(GameUi, remove), 152);
        assert_eq!(offset_of!(GameUi, is_open), 336);
        assert_eq!(offset_of!(GameUi, poll), 384);
        assert_eq!(BASE_API_SIZE, 392);
        assert_eq!(offset_of!(GameUi, picture_rgba), 592);
        assert_eq!(size_of::<GameUi>(), 600);
        let mut h = Host::default();
        let mut api = table(&mut h);
        assert!(api.supported());
        api.size = BASE_API_SIZE as u32;
        assert!(api.supported());
        assert!(api.upload_panda_icon().is_none());
        api.size = (BASE_API_SIZE - 1) as u32;
        assert!(!api.supported());
        api.size = size_of::<GameUi>() as u32;
        api.version = 2;
        assert!(!api.supported());
        api.version = 1;
        api.poll = None;
        assert!(!api.supported());
    }

    #[test]
    fn queued_registration_survives_reopens_and_only_our_live_launch_is_used() {
        let mut h = Host {
            add_status: UNAVAILABLE,
            ..Host::default()
        };
        let mut s = Session {
            observer: true,
            ..Session::default()
        };
        assert_eq!(s.pump(&table(&mut h), 0, true, Screen::Away), None);
        assert_eq!(s.id, Some(ID));
        h.home = true;
        h.result = ID + 1;
        assert_eq!(s.pump(&table(&mut h), 20, true, Screen::Home), None);
        assert_eq!(h.polled, ID);
        h.result = ID;
        assert_eq!(s.pump(&table(&mut h), 40, true, Screen::App(7)), None);
        h.result = ID;
        h.home = false;
        assert_eq!(s.pump(&table(&mut h), 60, true, Screen::Away), None);
        h.home = true;
        assert_eq!(s.pump(&table(&mut h), 80, true, Screen::Home), None);
        h.result = ID;
        assert_eq!(s.pump(&table(&mut h), 100, true, Screen::Home), Some(ID));
        assert_eq!(s.pump(&table(&mut h), 120, true, Screen::Home), None);
        assert_eq!(h.adds, 1);
        assert_eq!(s.pump(&table(&mut h), 140, false, Screen::Away), None);
        assert_eq!(h.removed, ID);
        assert_eq!(s.id, None);
    }

    #[test]
    fn legacy_fill_and_unavailable_events_never_create_two_tiles() {
        let mut h = Host {
            home: true,
            ..Host::default()
        };
        let mut s = Session::default();
        assert_eq!(s.pump(&table(&mut h), 0, true, Screen::Home), None);
        assert_eq!(h.adds, 0);
        h.home = false;
        h.add_status = UNSUPPORTED;
        assert_eq!(s.pump(&table(&mut h), 250, true, Screen::Away), None);
        assert_eq!(s.id, None);
        h.add_status = OK;
        h.poll_status = UNSUPPORTED;
        h.remove_status = UNAVAILABLE;
        assert_eq!(s.pump(&table(&mut h), 5250, true, Screen::Away), None);
        assert_eq!(h.removed, ID);
        assert!(s.retiring && s.id == Some(ID));
        h.remove_status = OK;
        assert_eq!(s.pump(&table(&mut h), 10250, true, Screen::Away), None);
        assert_eq!(s.id, None);
        assert_eq!(h.adds, 2);
    }

    #[test]
    fn getter_gap_or_reload_cannot_claim_another_apps_recycled_id() {
        for gap in [false, true] {
            let mut h = Host::default();
            let mut s = Session::default();
            s.observe_core(&table(&mut h), 1500);
            assert_eq!(s.pump(&table(&mut h), 0, true, Screen::Away), None);
            assert_eq!(s.id, Some(ID));
            h.polled = 0;
            h.home = true;
            h.result = ID; // Another mod owns the recycled id now.
            h.replacement = Some(ID + 1);
            if gap {
                s.suspend();
                s.observe_core(&table(&mut h), 1600);
            } else {
                // Same module and context, but the core tick counter reset.
                s.observe_core(&table(&mut h), 1);
            }
            assert!(s.display_id().is_some() && s.display_id() != Some(ID));
            assert_eq!(s.pump(&table(&mut h), 500, true, Screen::Home), None);
            assert_eq!(s.pump(&table(&mut h), 750, false, Screen::Away), None);
            assert_eq!((h.polled, h.removed), (0, 0));
            h.home = false;
            assert_eq!(s.pump(&table(&mut h), 1000, true, Screen::Away), None);
            assert_eq!((s.id, h.polled), (Some(ID + 1), ID + 1));
            h.home = true;
            h.result = ID;
            assert_eq!(s.pump(&table(&mut h), 1250, true, Screen::Home), None);
            h.result = ID + 1;
            assert_eq!(
                s.pump(&table(&mut h), 1500, true, Screen::Home),
                Some(ID + 1)
            );
            assert_eq!(s.pump(&table(&mut h), 1750, false, Screen::Away), None);
            assert_eq!(h.removed, ID + 1);
        }
    }

    #[test]
    fn api_only_uses_open_state_if_the_legacy_observer_could_not_install() {
        let mut h = Host::default();
        let mut s = Session::default();
        assert_eq!(s.pump(&table(&mut h), 0, true, Screen::Away), None);
        h.home = true;
        h.result = ID;
        assert_eq!(s.pump(&table(&mut h), 50, true, Screen::Away), Some(ID));
        assert_eq!(s.screen(Screen::Away), Screen::Home);
        h.home = false;
        assert_eq!(s.pump(&table(&mut h), 100, true, Screen::Away), None);
        assert_eq!(s.screen(Screen::Away), Screen::Away);
    }

    #[test]
    fn a_launch_seen_on_one_tick_is_handed_on_once_by_the_other() {
        let mut h = Host::default();
        let mut s = Session { observer: true, ..Session::default() };
        assert_eq!(s.pump(&table(&mut h), 0, true, Screen::Away), None);
        h.home = true;
        h.result = ID;
        s.observed = Screen::Home;
        s.launch = s.pump(&table(&mut h), 50, true, Screen::Home);
        assert_eq!(s.hand_on(), (Screen::Home, Some(ID)));
        assert_eq!(s.hand_on(), (Screen::Home, None));
    }
}
