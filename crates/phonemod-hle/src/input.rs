//! Pad input for the mods-folder DLL, taken where the title takes it: the
//! title's GameInput. The DLL calls the loader's `GameInputCreate` through
//! the title's own bound import (larp hands every caller the one input
//! object), and wraps the object's reading methods; the first reading seen
//! gets its `GetGamepadState` slot (0xb0) wrapped. Each pad read the title
//! makes then goes to the shop menu first (`settings::menu::input`, larp's
//! rules), and the title gets what the menu leaves it: nothing while the
//! page is open, no Y during a "Hold Y" hold, a given-back tap of Y.
//!
//! Slots per the GDK's IGameInput / IGameInputReading order (larp-hle
//! gameinput.rs lists the same): 4 current, 5 next, 6 previous reading;
//! reading slots 5 timestamp, 14 and 15 keyboard count and state, 22 pad.
//! VODKA reports the same keyboard action in the mapped pad and the
//! keyboard device. While PandaMart owns the phone, leave the title
//! neither copy. Never inspect the keyboard buffer or remap its keys.
//!
//! That is gameinput.rs. On Linux PengVIn's host hands each pad poll and
//! key to the mod (pengvin.rs); both give it to the menu in `give`.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::settings::menu::{self, Share};

#[cfg(windows)]
mod gameinput;
#[cfg(windows)]
pub use gameinput::install;
#[cfg(target_os = "linux")]
mod pengvin;
#[cfg(target_os = "linux")]
pub use pengvin::{key, pad};

const A: u32 = 0x4;
const B: u32 = 0x8;
const Y: u32 = 0x20;
const UP: u32 = 0x40;
const DOWN: u32 = 0x80;
const LEFT: u32 = 0x100;
const RIGHT: u32 = 0x200;
const LEFT_SHOULDER: u32 = 0x400;
const RIGHT_SHOULDER: u32 = 0x800;

#[cfg(target_os = "linux")]
pub use larp_loader::pengvin_mod::input::Pad as GamepadState;
#[cfg(windows)]
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct GamepadState {
    pub buttons: u32,
    pub left_trigger: f32,
    pub right_trigger: f32,
    pub left_x: f32,
    pub left_y: f32,
    pub right_x: f32,
    pub right_y: f32,
}

/// Pad reads seen and reads changed, for the log.
static READS: AtomicU64 = AtomicU64::new(0);
static CHANGED: AtomicU64 = AtomicU64::new(0);

// Installed only by the isolated test DLL. Query the current registration
// at the last possible moment, never enqueue input in the runner's file.
static TEST_CALL_CLOCK: std::sync::OnceLock<fn() -> Option<u64>> = std::sync::OnceLock::new();

pub fn set_test_call_clock(clock: fn() -> Option<u64>) {
    let _ = TEST_CALL_CLOCK.set(clock);
}

// Back crouches when the incoming toast is the only phone UI.
// Only try a brief Down (a hold can open the character selector).
// Never synthesize a gameplay Back, Up or Accept.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(u8)]
enum Reject { Inactive, Down, Released, Ignore }

fn rejection(age: Option<u64>) -> Reject {
    match age {
        Some(0..=165) => Reject::Down,
        Some(166..=999) => Reject::Released,
        Some(1000..=16_000) => Reject::Ignore,
        _ => Reject::Inactive,
    }
}

fn decline_call(buttons: u32, step: Reject) -> u32 {
    let safe = buttons & !(UP | A);
    match step {
        Reject::Down => safe | DOWN,
        Reject::Released | Reject::Ignore => safe,
        Reject::Inactive => buttons,
    }
}

fn test_call_input(buttons: u32, age: Option<u64>, stamp: u64) -> u32 {
    static LAST: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
    let step = rejection(age);
    if LAST.load(Ordering::Relaxed) != step as u8
        && LAST.swap(step as u8, Ordering::Relaxed) != step as u8
        && let Some(ms) = age
    {
        if step == Reject::Ignore {
            tracing::warn!("test DND: still ringing after {ms} ms, suppressing answer only");
        } else {
            tracing::info!("test DND: pad {step:?} at {ms} ms, reading {stamp}");
        }
    }
    decline_call(buttons, step)
}

#[test]
fn test_decline_only_pulses_during_a_registered_call() {
    let original = A | UP | LEFT | RIGHT_SHOULDER;
    let other = LEFT | RIGHT_SHOULDER;
    let held = |age| decline_call(original, rejection(age));
    assert_eq!(held(None), original);
    assert_eq!(held(Some(20)), other | DOWN);
    assert_eq!(held(Some(225)), other);
    assert_eq!(held(Some(550)), other);
    assert_eq!(held(Some(1800)), other);
    assert_eq!(held(Some(2000)), other);
    assert_eq!(held(Some(15_400)), other);
    assert_eq!(held(Some(16_001)), original);
    assert_eq!(decline_call(0, rejection(None)), 0);
}

// Current, next and previous readings all share GetGamepadState. A history
// read must not put yesterday's direction back after the player let go.
// GameInput's clock is shared across devices, even on reconnection.
fn walk_sample(latest: &mut Option<u64>, sample: Option<(u64, [f32; 2])>) -> Option<[f32; 2]> {
    let Some((stamp, axes)) = sample else {
        // Stop immediately on a failed read. Keep the watermark so an
        // older historical sample still cannot revive movement.
        return Some([0.; 2]);
    };
    // Rereading the same held state refreshes the 250 ms walk timeout.
    // Compare elapsed ticks modulo u64 so a wrapped clock advances too.
    if latest.is_some_and(|last| stamp.wrapping_sub(last) >= 1u64 << 63) {
        return None;
    }
    *latest = Some(stamp);
    Some(axes)
}

fn note_walk(sample: Option<(u64, [f32; 2])>) {
    // Serialize the comparison and publication together across polling
    // threads. Never hold this lock while calling GameInput or the menu.
    static LATEST: Mutex<Option<u64>> = Mutex::new(None);
    let mut latest = LATEST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some([x, y]) = walk_sample(&mut latest, sample) {
        crate::settings::shop::note_walk(x, y);
    }
}

/// One reading of the pad, made `stamp`: the menu sees it first (with the
/// actions `keys` held on a keyboard), and it keeps what the menu leaves the
/// title.
fn give(s: &mut GamepadState, stamp: u64, keys: u32) -> Share {
    READS.fetch_add(1, Ordering::Relaxed);
    let b = s.buttons;
    let mut held = keys;
    for (bit, action) in [
        (UP, menu::UP),
        (DOWN, menu::DOWN),
        (LEFT, menu::LEFT),
        (RIGHT, menu::RIGHT),
        (A, menu::CONFIRM),
        (B, menu::BACK),
        (LEFT_SHOULDER, menu::PREV_PAGE),
        (RIGHT_SHOULDER, menu::NEXT_PAGE),
        (Y, menu::SHOP_KEY),
    ] {
        if b & bit != 0 {
            held |= action;
        }
    }
    let anything = b != 0 || keys != 0 || [s.left_x, s.left_y, s.right_x, s.right_y].iter().any(|v| v.abs() > 0.3) || s.left_trigger > 0.1 || s.right_trigger > 0.1;
    let share = menu::input(held, anything, stamp, [s.left_x, s.left_y]);
    match share {
        Share::All => {}
        Share::Nothing => {
            *s = GamepadState { buttons: 0, left_trigger: 0.0, right_trigger: 0.0, left_x: 0.0, left_y: 0.0, right_x: 0.0, right_y: 0.0 };
        }
        Share::NoY => s.buttons &= !Y,
        Share::WithY => s.buttons |= Y,
        Share::Pad(action) => {
            let buttons = match action {
                menu::UP => UP,
                menu::DOWN => DOWN,
                menu::LEFT => LEFT,
                menu::RIGHT => RIGHT,
                menu::CONFIRM => A,
                _ => 0,
            };
            *s = GamepadState { buttons, left_trigger: 0.0, right_trigger: 0.0, left_x: 0.0, left_y: 0.0, right_x: 0.0, right_y: 0.0 };
        }
    }
    if !menu::phone_owns_keys() && let Some(dir) = menu::navigation() {
        s.buttons = match dir {
            menu::UP => UP, menu::DOWN => DOWN, menu::LEFT => LEFT, menu::RIGHT => RIGHT, _ => 0,
        };
    }
    // Apply after menu dispatch so synthesized Down cannot navigate the shop,
    // trigger a valet action, or cancel a household interaction.
    if let Some(clock) = TEST_CALL_CLOCK.get() {
        s.buttons = test_call_input(s.buttons, clock(), stamp);
    }
    if share != Share::All {
        CHANGED.fetch_add(1, Ordering::Relaxed);
    }
    note_walk(Some((stamp, [s.left_x, s.left_y])));
    share
}

/// Pad reads seen and how many the menu changed.
pub fn counts() -> (u64, u64) {
    (READS.load(Ordering::Relaxed), CHANGED.load(Ordering::Relaxed))
}

#[test]
fn older_stick_reads_cannot_undo_a_release_or_cancel_a_new_direction() {
    let mut latest = None;
    let held = [0.5, 1.];
    let neutral = [0.; 2];
    assert_eq!(walk_sample(&mut latest, Some((100, held))), Some(held));
    assert_eq!(walk_sample(&mut latest, Some((110, neutral))), Some(neutral));
    assert_eq!(walk_sample(&mut latest, Some((100, held))), None);
    assert_eq!(walk_sample(&mut latest, Some((105, held))), None);
    assert_eq!(walk_sample(&mut latest, Some((120, held))), Some(held));
    assert_eq!(walk_sample(&mut latest, Some((110, neutral))), None);
    assert_eq!(walk_sample(&mut latest, Some((120, held))), Some(held));
}

#[test]
fn walk_accepts_first_zero_and_stops_on_failed_reads() {
    let mut latest = None;
    let held = [1., 0.];
    assert_eq!(walk_sample(&mut latest, None), Some([0.; 2]));
    assert_eq!(walk_sample(&mut latest, Some((0, held))), Some(held));
    assert_eq!(walk_sample(&mut latest, Some((10, held))), Some(held));
    assert_eq!(walk_sample(&mut latest, None), Some([0.; 2]));
    assert_eq!(walk_sample(&mut latest, Some((5, held))), None);
    assert_eq!(walk_sample(&mut latest, Some((11, held))), Some(held));
}

#[test]
fn historical_stick_sample_before_clock_wrap_is_stale() {
    let mut latest = None;
    let held = [1., 0.];
    assert_eq!(walk_sample(&mut latest, Some((u64::MAX, held))), Some(held));
    assert_eq!(walk_sample(&mut latest, Some((0, [0.; 2]))), Some([0.; 2]));
    assert_eq!(walk_sample(&mut latest, Some((u64::MAX, held))), None);
}
