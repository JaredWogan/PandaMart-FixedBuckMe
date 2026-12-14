//! Feasibility tests for the owner's stretch goals (a yacht, the cruise
//! ship, staff, a club; phone-mod\STRETCH.md). A child of shoprooms: it
//! makes vehicles and peds the way the rooms make props (on the maker
//! thread, with one frame of the scripts' Native module pushed so its own
//! task type is used, the task pinned until done) and every request passes
//! the same guard on the title's 400-entry script entity table. Nothing
//! runs unless `LARP_STRETCH` is set; nothing is kept or saved.
//!
//! `LARP_STRETCH=<step>@<world s>|...`, a step being
//! - `obj:<model>:x,y,z,h[:snap]`: an object (a test prop of the rooms;
//!   left where it is put unless `snap`);
//! - `veh:<model>:x,y,z,h` / `ped:<model>:x,y,z,h`: a vehicle or a ped
//!   (heading degrees, 0 north, counter-clockwise);
//! - slide:0xkey:x,y,z:metres[:heading]: make a temporary copy, move it
//!   along world X, return it and release it. Only a staged copy is eligible.
//! - view:x,y,z:x,y,z: fixed camera for comparing a copy to its background.
//! - `attach:<obj model>:<veh n>:ox,oy,oz[:collide]`: the object (made by
//!   an obj step) attached to vehicle n (0 the first made) at that offset;
//! - `drive:<veh n>`: the player put in its driver's seat, engine on;
//! - `put:x,y,z`: the player put there (does he stand on what is there?);
//! - `puton:<obj model>`: the player put on the first surface a ray from
//!   above meets at the made object's middle (its collision, if any);
//! - `dims:<model>,<model>...`: each box by name or raw 0x key (up to 500 m);
//! - `releaseped:<ped n>`: hand a test ped back to the game.
//! - `keep:<ped n>`: the ped blocks events (no fleeing), keeps its task;
//! - `scen:<ped n>:<scenario name>`: TASK_START_SCENARIO_IN_PLACE_HASH;
//! - `stand:<ped n>`: TASK_STAND_STILL (forever);
//! - `cars:<r>`: every vehicle within r m of the player: model key, place,
//!   heading, model box and the floor it covers (min and max x, y), for a
//!   garage's car spots (R19.1);
//! - `garages`: every owned garage's spots and the vehicles parked there
//!   (the phone's figures);
//! - `look`: one line now (it is also logged every second while anything
//!   made here exists): places, speeds, attachment, scenario use, the
//!   script entity table.
//! Cells: ATTACH_ENTITY_TO_ENTITY (entity 2, entity 2, bone, offset 2,
//! rotation 2, four flags, vertex) and the creation blocks: scripthook-vi's
//! NativeDB for build 1794606036 [C]; the ped block as CptnTrainer's
//! scriptspawn [C, AGPL-3.0, "worldsmith by worldsmithh"]; the vehicle block
//! as shopphotos.rs (the title's own call, args-smoke.txt) [M].

use super::{Rooms, call, dims, mm3, place, read, script_pool, token_of, u64_at, unplace, with_program, Prop, RESERVE_FOR_GAME, TASK_PIN, TASK_UNPIN};
use crate::modaddr::Addr;
use std::sync::Mutex;

const CREATE_VEHICLE: Addr = Addr(0x4a8_0260);
const CREATE_PED: Addr = Addr(0x4bc_8dc0);
const ATTACH: Addr = Addr(0x3c0_5b90);
const IS_ATTACHED: Addr = Addr(0x3c0_dc90);
const SPEED: Addr = Addr(0x3c0_a900);
const INTO_VEHICLE: Addr = Addr(0x4bf_8ea0);
const ENGINE_ON: Addr = Addr(0x4a9_3160);
const BLOCK_EVENTS: Addr = Addr(0x4bd_5cb0);
const KEEP_TASK: Addr = Addr(0x4bd_95e0);
const FLEE_ATTRIBUTES: Addr = Addr(0x4bd_8d60);
const SCENARIO_IN_PLACE: Addr = Addr(0x44c_85f0);
const STAND_STILL: Addr = Addr(0x44c_84e0);
const USING_SCENARIO: Addr = Addr(0x445_fc30);
const FREEZE: Addr = Addr(0x3c0_8a00);
const GET_COORDS: Addr = Addr(0x3c0_9d00);
const SET_COORDS: Addr = Addr(0x3c1_3760);
const SET_HEADING: Addr = Addr(0x3c1_3b80);
/// GET_ENTITY_HEADING (entity 2): radians (shoprooms' probes; 0 north,
/// counter-clockwise). SET_ENTITY_COORDS_NO_OFFSET (entity 2, place 2, three
/// flags, a u32).
const GET_HEADING: Addr = Addr(0x3c0_9ed0);
const SET_COORDS_NO_OFFSET: Addr = Addr(0x3c1_36d0);
/// IS_ENTITY_A_MISSION_ENTITY (entity 2) -> bool; GET_ENTITY_SCRIPT (entity
/// 2) -> the owning script's hash (NativeDB for this build).
const IS_MISSION_ENTITY: Addr = Addr(0x3c0_d820);
const ENTITY_SCRIPT: Addr = Addr(0x3c0_a820);
const REQUEST_COLLISION: Addr = Addr(0x446_9e80);
const DOES_EXIST: Addr = Addr(0x3c0_7510);
const RELEASE_PED: Addr = Addr(0x3c1_2f70);
const IN_WATER: Addr = Addr(0x3c0_e0a0);
const WATER_HEIGHT: Addr = Addr(0x4a8_79a0);
/// "System.Threading.Tasks.Task`1<RSGS.Core.Vehicle>" / "...<RSGS.Core.Ped>".
const VEHICLE_TASK: u64 = 0xb160_382e_3f59_ff92;
const PED_TASK: u64 = 0x50c4_00f3_3d4a_0d55;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Vehicle,
    Ped,
}

struct Made {
    kind: Kind,
    name: String,
    model: u64,
    task: usize,
    holder: [u64; 4],
    since: u64,
    entity: [u64; 2],
    done: bool,
    last: [f32; 3],
}

struct Stretch {
    steps: Vec<(String, u64, bool)>,
    made: Vec<Made>,
    slide: Option<Slide>,
    next_look: u64,
    /// `follow` steps: (ped n, vehicle n, offset forward/right/up, heading
    /// turn): the ped re-placed on every tick.
    follow: Vec<(usize, usize, [f32; 3], f32)>,
}

static STATE: Mutex<Option<Stretch>> = Mutex::new(None);

/// The cruise ship rig (`rig` step): a made object put on every call of the
/// hook (at most every 8 ms) at a made vehicle's x and y, a fixed z, and its
/// heading turned by `turn` degrees; no attachment, so the vehicle's pitch
/// and roll never reach it (run 545: a rigid attach swung the ship -11..+48 m).
struct Rig {
    boat: [u64; 2],
    ship: [u64; 2],
    turn: f32,
    z: f32,
    /// Hull pivot relative to the walking plate, forward and right in metres.
    offset: [f32; 2],
    next: u64,
    next_log: u64,
    moves: u64,
    /// A deck plate put with the ship (`rigplate`), its z, the player; he is
    /// moved by the boat's travel while he stands on it.
    plate: Option<([u64; 2], f32, [u64; 2])>,
    /// Forward/right position on the level plate during a captain's voyage.
    walk: Option<([f32; 2], f32)>,
    /// Temporary room shells and extra floors relative to the same boat.
    rooms: Vec<([u64; 2], u64, [f32; 3])>,
    /// The boat's speed kept up on every put (`push`), m/s; 0 off.
    push: f32,
    last: Option<[f32; 3]>,
    carried: u64,
    /// Milliseconds between its log lines (1 s in tests, 30 s for the sold
    /// cruise ship).
    log_every: u64,
}

/// The sold cruise ship's rig (shopcruise.rs): the ship and its deck plate
/// put on the hidden boat on every hook call; the player standing on the
/// plate moved by the boat's travel.
pub(super) fn rig_set(boat: [u64; 2], ship: [u64; 2], turn: f32, z: f32, offset: [f32; 2], plate: ([u64; 2], f32, [u64; 2])) {
    *RIG.lock().unwrap_or_else(|e| e.into_inner()) = Some(Rig { boat, ship, turn, z, offset, next: 0, next_log: 0, moves: 0, plate: Some(plate), walk: None, rooms: Vec::new(), push: 0.0, last: None, carried: 0, log_every: 30_000 });
}

pub(super) fn rig_rooms(boat: [u64; 2], parts: Vec<([u64; 2], u64, [f32; 3])>) -> bool {
    let mut guard = RIG.lock().unwrap_or_else(|e| e.into_inner());
    let Some(r) = guard.as_mut().filter(|r| r.boat == boat && r.plate.is_some()) else { return false };
    r.rooms = parts;
    true
}

/// The maker advances local steps. The rig adds the boat's pose each frame.
pub(super) fn rig_walk(boat: [u64; 2], position: Option<([f32; 2], f32)>) -> bool {
    let mut guard = RIG.lock().unwrap_or_else(|e| e.into_inner());
    let Some(r) = guard.as_mut().filter(|r| r.boat == boat && r.plate.is_some()) else { return false };
    if r.walk.is_some() != position.is_some() {
        r.last = None;
    }
    r.walk = position;
    true
}

pub(super) fn rig_clear() {
    *RIG.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The boat was put somewhere else at once (a skip): the next put does not
/// carry him by that jump (the caller puts him).
pub(super) fn rig_jumped() {
    if let Some(r) = RIG.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        r.last = None;
    }
}

/// The script camera `back` m behind vehicle `v` and `up` m above it by its
/// heading, looking at a point `ahead` m in front of it and `lup` m up
/// (the `behind` step's tick; run 664).
///
/// # Safety
/// As `call`; `v` a live vehicle, `cam` the rooms' script camera.
pub(super) unsafe fn behind_frame(image: usize, cam: i32, v: [u64; 2], back: f32, up: f32, ahead: f32, lup: f32) {
    // SAFETY: by contract.
    unsafe {
        let h = f32::from_bits(call(image + GET_HEADING, &[v[0], v[1]])[0] as u32);
        let fw = [-h.sin(), h.cos()];
        let oq = place([-fw[0] * back, -fw[1] * back, up]);
        call(image + ATTACH_CAM, &[cam as u32 as u64, v[0], v[1], oq[0], oq[1], 0]);
        let lq = place([fw[0] * ahead, fw[1] * ahead, lup]);
        call(image + POINT_CAM_AT_ENTITY, &[cam as u32 as u64, v[0], v[1], lq[0], lq[1], 0]);
    }
}

static RIG: Mutex<Option<Rig>> = Mutex::new(None);
/// The follow camera: vehicle, metres behind, up, the point looked at
/// (ahead, up).
static FOLLOW: Mutex<Option<([u64; 2], f32, f32, f32, f32)>> = Mutex::new(None);
const SET_ROTATION: Addr = Addr(0x3c1_4d00);
/// SET_VEHICLE_FORWARD_SPEED (vehicle 2, m/s, bool).
const FORWARD_SPEED: Addr = Addr(0x4a9_33c0);
const SET_VISIBLE: Addr = Addr(0x3c1_4f80);
/// ATTACH_CAM_TO_ENTITY (cam, entity 2, offset 2, relative) and
/// POINT_CAM_AT_ENTITY (cam, entity 2, offset 2, bool) (NativeDB: cells 1 2 2 1).
const ATTACH_CAM: Addr = Addr(0x3cc_d8e0);
/// IS_PED_RUNNING_TASK_ITEM_INTERACTION (ped 2, bool), GET_ITEM_INTERACTION_STATE
/// (ped 2), _GET_ITEM_INTERACTION_ENTITY_FROM_PED (ped 2, int), CLEAR_PED_TASKS,
/// CLEAR_PED_TASKS_IMMEDIATELY (NativeDB names, this build's handlers).
const ITEM_RUNNING: Addr = Addr(0x44c_08d0);
const ITEM_STATE: Addr = Addr(0x44b_ef20);
const ITEM_ENTITY: Addr = Addr(0x44b_eeb0);
const CLEAR_TASKS: Addr = Addr(0x44b_d630);
const CLEAR_NOW: Addr = Addr(0x44b_d5c0);
const POINT_CAM_AT_ENTITY: Addr = Addr(0x3cd_5560);

/// On every call of the shop's hook (any script thread, inside a native
/// call): the rig's ship put where the boat is.
///
/// # Safety
/// As `call`.
pub(super) unsafe fn rig_frame(image: usize, now: u64) {
    let Ok(mut guard) = RIG.try_lock() else { return };
    let Some(r) = guard.as_mut() else { return };
    if now < r.next {
        return;
    }
    r.next = now + 8;
    // SAFETY: by contract; both entities were made by this mod.
    unsafe {
        if call(image + DOES_EXIST, &[r.boat[0], r.boat[1]])[0] & 0xff == 0 || call(image + DOES_EXIST, &[r.ship[0], r.ship[1]])[0] & 0xff == 0 {
            tracing::warn!("stretch rig: the boat or the ship is gone; rig off");
            *guard = None;
            return;
        }
        let b = unplace(&call(image + GET_COORDS, &[r.boat[0], r.boat[1], 1]));
        let h = f32::from_bits(call(image + GET_HEADING, &[r.boat[0], r.boat[1]])[0] as u32);
        if !h.is_finite() || !b.iter().all(|v| v.is_finite()) {
            return;
        }
        let origin = super::cruise::deck::world(b, h, r.offset, r.z);
        let logged = now >= r.next_log;
        if logged {
            r.next_log = now + r.log_every;
            let sp = unplace(&call(image + GET_COORDS, &[r.ship[0], r.ship[1], 1]));
            tracing::info!("stretch rig: boat ({:.2} {:.2} {:.2}) heading {:.1}, speed {:.1}; ship read back ({:.2} {:.2} {:.2}), {:.2} m from where it was last put ({} puts)", b[0], b[1], b[2], h.to_degrees(), f32::from_bits(call(image + SPEED, &[r.boat[0], r.boat[1]])[0] as u32), sp[0], sp[1], sp[2], ((sp[0] - origin[0]).powi(2) + (sp[1] - origin[1]).powi(2)).sqrt(), r.moves);
        }
        let q = place(origin);
        call(image + SET_COORDS_NO_OFFSET, &[r.ship[0], r.ship[1], q[0], q[1], 0, 0, 0, 0]);
        let rot = place([0.0, 0.0, h + r.turn.to_radians()]);
        call(image + SET_ROTATION, &[r.ship[0], r.ship[1], rot[0], rot[1], 2, 1]);
        r.moves += 1;
        if r.push > 0.0 {
            call(image + FORWARD_SPEED, &[r.boat[0], r.boat[1], f(r.push), 0]);
        }
        if let Some((plate, pz, me)) = r.plate {
            let pq = place([b[0], b[1], pz]);
            call(image + SET_COORDS_NO_OFFSET, &[plate[0], plate[1], pq[0], pq[1], 0, 0, 0, 0]);
            let prot = place([0.0, 0.0, h]);
            call(image + SET_ROTATION, &[plate[0], plate[1], prot[0], prot[1], 2, 1]);
            for &(entity, model, [fw, rt, z]) in &r.rooms {
                if call(image + DOES_EXIST, &entity)[0] & 255 == 0 || call(image + super::GET_ENTITY_MODEL, &entity)[0] != model { continue; }
                let q = place(super::cruise::deck::world(b, h, [fw, rt], z));
                call(image + SET_COORDS_NO_OFFSET, &[entity[0], entity[1], q[0], q[1], 0, 0, 0, 0]);
                call(image + SET_ROTATION, &[entity[0], entity[1], prot[0], prot[1], 2, 1]);
            }
            let top = pz;
            let pz = r.walk.map_or(pz, |(_, z)| z);
            let p = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
            let on = ((p[0] - b[0]).powi(2) + (p[1] - b[1]).powi(2)).sqrt() < 30.0 && (p[2] - pz).abs() < 6.0;
            // (Only while the boat moves: at rest he walks the deck, which a
            // place set on every put would stop: run 669.)
            let moved = r.last.is_some_and(|l| ((b[0] - l[0]).powi(2) + (b[1] - l[1]).powi(2)).sqrt() > 0.03);
            if let Some((step, _)) = r.walk {
                if on && pz < top && !r.rooms.is_empty() {
                    super::cruise::light_room(image, b, h, pz);
                }
                // Keep the plate frozen and level. Never warp the player onto
                // it from elsewhere. Leave vertical motion to the title.
                if on && p[2] > pz + 1.8 && h.is_finite() {
                    let target = super::cruise::deck::world(b, h, step, p[2]);
                    let t = place(target);
                    call(image + SET_COORDS_NO_OFFSET, &[me[0], me[1], t[0], t[1], 1, 1, 0, 0]);
                    r.carried += 1;
                }
            } else if let (true, true, Some(l)) = (on, moved, r.last) {
                let t = place([p[0] + b[0] - l[0], p[1] + b[1] - l[1], p[2]]);
                call(image + SET_COORDS_NO_OFFSET, &[me[0], me[1], t[0], t[1], 0, 0, 0, 0]);
                r.carried += 1;
            }
            if logged {
                let (dx, dy) = (p[0] - b[0], p[1] - b[1]);
                let (fw, rt) = (-h.sin() * dx + h.cos() * dy, h.cos() * dx + h.sin() * dy);
                tracing::info!("stretch rig: the player at forward {fw:.2} right {rt:.2} z {:.2} of the boat, on the plate {on}, carried {} times", p[2], r.carried);
            }
        }
        r.last = Some(b);
    }
}

/// joaat, the hash of the scenarios' names (as script_hashes.tsv lists them).
fn joaat(text: &str) -> u32 {
    let mut h: u32 = 0;
    for c in text.to_ascii_lowercase().bytes() {
        h = h.wrapping_add(u32::from(c));
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

fn f(v: f32) -> u64 {
    u64::from(v.to_bits())
}

/// The entity of the n-th made vehicle or ped (of that kind) that exists.
fn entity_of_made(list: &[Made], kind: Kind, n: usize) -> Option<[u64; 2]> {
    list.iter().filter(|m| m.kind == kind && m.entity != [0; 2]).nth(n).map(|m| m.entity)
}

fn nums(s: &str) -> Vec<f32> {
    s.split(',').filter_map(|x| x.trim().parse().ok()).collect()
}

/// A bounded movement check for one newly requested prop. Never search
/// the map for a matching model: the original may be a static building.
struct Slide {
    key: u64,
    origin: [f32; 3],
    metres: f32,
    heading: f32,
    start: u64,
    until: u64,
    handle: Option<[u64; 2]>,
    next_sample: u64,
    next_probe: u64,
}

fn slide_position(origin: [f32; 3], metres: f32, elapsed: u64) -> [f32; 3] {
    // Hold at both ends to compare a stable shot and the collision mask.
    let fraction = match elapsed {
        0..=10_000 => 0.0,
        10_001..=20_000 => (elapsed - 10_000) as f32 / 10_000.0,
        20_001..=30_000 => 1.0,
        30_001..=40_000 => (40_000 - elapsed) as f32 / 10_000.0,
        _ => 0.0,
    };
    [origin[0] + metres * fraction, origin[1], origin[2]]
}

// Cast across the object's local width. Count only hits on the copy itself.
// This tests the surface, not whether a player can ride it.
unsafe fn cross_section(image: usize, h: [u64; 2], at: [f32; 3], bounds: ([f32; 3], [f32; 3]), heading: f32) -> (u32, u32) {
    let (lo, hi) = bounds;
    let mut mask = 0;
    let mut complete = 0;
    for (i, x) in [0.012, 0.25, 0.5, 0.75, 0.988].iter().enumerate() {
        for (j, z) in [0.1, 0.5, 0.988].iter().enumerate() {
            let bit = 1 << (i * 3 + j);
            let (sin, cos) = heading.to_radians().sin_cos();
            let dx = lo[0] + (hi[0] - lo[0]) * x;
            let point = |y| place([at[0] + dx * cos - y * sin, at[1] + dx * sin + y * cos, at[2] + lo[2] + (hi[2] - lo[2]) * z]);
            let a = point(lo[1] - 0.4);
            let b = point(hi[1] + 0.4);
            let (mut hit, mut end, mut normal, mut entity) = ([0u64; 4], [0u64; 4], [0u64; 4], [0u64; 4]);
            // SAFETY: synchronous probe on the maker thread with full vector output buffers.
            unsafe {
                let ray = call(image + super::LOS_PROBE, &[a[0], a[1], b[0], b[1], 511, 0, 0, 0])[0];
                let result = call(image + super::SHAPE_RESULT, &[
                    ray, hit.as_mut_ptr() as u64, end.as_mut_ptr() as u64, normal.as_mut_ptr() as u64, entity.as_mut_ptr() as u64, 0,
                ])[0] as u32;
                if result == 2 {
                    complete += 1;
                    if hit[0] & 255 != 0 && [entity[0], entity[1]] == h {
                        mask |= bit;
                    }
                }
            }
        }
    }
    (mask, complete)
}

impl Slide {
    /// # Safety
    /// Only on the rooms maker thread while the scene is live.
    unsafe fn advance(&mut self, image: usize, s: &Rooms, now: u64) -> bool {
        if now >= self.until {
            tracing::info!("slide: {:#x} finished, copy {:x?}", self.key, self.handle);
            return false;
        }
        let Some(p) = s.props.iter().find(|p| {
            p.room.is_none() && p.extra.is_none() && p.model == self.key && p.at == self.origin && p.until == self.until
        }) else {
            tracing::warn!("slide: {:#x} no staged prop", self.key);
            return false;
        };
        if p.state != super::PropState::Made {
            return true;
        }
        let h = p.entity;
        // SAFETY: use the creation task's two-cell handle. Stop on a lost,
        // replaced, mismatched or attached object before changing its position.
        unsafe {
            if h == [0; 2] || self.handle.is_some_and(|old| old != h)
                || call(image + DOES_EXIST, &h)[0] & 255 == 0
                || call(image + super::GET_ENTITY_MODEL, &h)[0] != self.key
                || call(image + IS_ATTACHED, &h)[0] & 255 != 0 {
                tracing::warn!("slide: {:#x} lost the copy", self.key);
                return false;
            }
            self.handle = Some(h);
            let elapsed = now.saturating_sub(self.start);
            let to = slide_position(self.origin, self.metres, elapsed);
            if now >= self.next_sample {
                // Read before sending the next command, including while at rest.
                let actual = unplace(&call(image + GET_COORDS, &[h[0], h[1], 1]));
                tracing::info!("slide: {:#x} copy {h:x?} t {elapsed} measured {actual:.3?} target {to:.3?}", self.key);
                self.next_sample = now + 500;
                if elapsed >= self.next_probe && elapsed % 20_000 < 10_000 {
                    if let Some(bounds) = super::measured_box(image, self.key, 500.0) {
                        let here = cross_section(image, h, actual, bounds, self.heading);
                        let origin = cross_section(image, h, self.origin, bounds, self.heading);
                        tracing::info!("slide: {:#x} t {elapsed} collision (mask, completed) here {here:?} origin {origin:?}", self.key);
                    }
                    self.next_probe += 20_000;
                }
            }
            if (10_000..=20_250).contains(&elapsed) || (30_000..=40_250).contains(&elapsed) {
                let q = place(to);
                call(image + SET_COORDS_NO_OFFSET, &[h[0], h[1], q[0], q[1], 0, 0, 0, 0]);
            }
        }
        true
    }
}

/// On the maker thread, with the world begun.
///
/// # Safety
/// As `call`, on the rooms' maker thread.
pub(super) unsafe fn tick(image: usize, me: [u64; 2], s: &mut Rooms, now: u64, world: u64) {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        let Some(v) = super::switch("LARP_STRETCH") else { return };
        let steps = v
            .split('|')
            .filter_map(|g| {
                let (what, at) = g.trim().rsplit_once('@')?;
                Some((what.trim().to_owned(), (at.trim().trim_start_matches('w').parse::<f64>().ok()? * 1000.0) as u64, false))
            })
            .collect::<Vec<_>>();
        tracing::info!("stretch: on, {} steps", steps.len());
        *guard = Some(Stretch { steps, slide: None, made: Vec::new(), next_look: 0, follow: Vec::new() });
    }
    let Some(st) = guard.as_mut() else { return };
    let Some(maker) = s.maker else { return };
    // SAFETY: by contract, throughout.
    unsafe {
        // Polls: a task ends with status 5 (+0x12) and its entity at +0x28.
        for m in st.made.iter_mut().filter(|m| !m.done && m.task != 0) {
            let Some(b) = read(m.task, 0x40) else { continue };
            let status = b.get(0x12).copied().unwrap_or(0);
            if status == 5 || status == 6 || status == 7 || now > m.since + 30_000 {
                let entity = [u64_at(&b, 0x28), u64_at(&b, 0x30)];
                let unpin: extern "C" fn(*mut u64) = std::mem::transmute(image + TASK_UNPIN);
                let mut h = m.holder;
                unpin(h.as_mut_ptr());
                m.done = true;
                let exists = entity[0] != 0 && call(image + DOES_EXIST, &[entity[0], entity[1]])[0] & 0xff != 0;
                if exists {
                    m.entity = entity;
                    let at = unplace(&call(image + GET_COORDS, &[entity[0], entity[1], 1]));
                    m.last = at;
                    let d = dims(image, m.model);
                    tracing::info!("stretch: {:?} {} made after {} ms at ({:.2} {:.2} {:.2}); model box {:?}; script entity table {:?}", m.kind, m.name, now - m.since, at[0], at[1], at[2], d, script_pool(image));
                } else {
                    tracing::warn!("stretch: {:?} {} not made: status {status} after {} ms", m.kind, m.name, now - m.since);
                }
            }
        }
        let due: Vec<String> = st
            .steps
            .iter_mut()
            .filter(|x| !x.2 && world >= x.1)
            .map(|x| {
                x.2 = true;
                x.0.clone()
            })
            .collect();
        for step in due {
            let parts: Vec<&str> = step.split(':').collect();
            let entity_of = |list: &[Made], kind: Kind, n: usize| list.iter().filter(|m| m.kind == kind && m.entity != [0; 2]).nth(n).map(|m| m.entity);
            match parts.as_slice() {
                [k @ ("veh" | "ped"), model, at] => {
                    let p = nums(at);
                    if p.len() < 4 {
                        continue;
                    }
                    if let Some((in_use, cap)) = script_pool(image) {
                        if in_use + 1 > cap as i32 - RESERVE_FOR_GAME {
                            tracing::warn!("stretch: {step} refused by the guard ({in_use} of {cap} in use)");
                            continue;
                        }
                    }
                    let kind = if *k == "veh" { Kind::Vehicle } else { Kind::Ped };
                    let key = mm3(&model.to_ascii_lowercase());
                    let Some(token) = token_of(maker.native, if kind == Kind::Vehicle { VEHICLE_TASK } else { PED_TASK }) else {
                        tracing::warn!("stretch: no {kind:?} task type in the Native module");
                        continue;
                    };
                    let q = place([p[0], p[1], p[2]]);
                    let cells: Vec<u64> = match kind {
                        Kind::Vehicle => vec![key, 0, 0, 0xffff_ffff_0000_0000, q[0], q[1], f(p[3].to_radians()), 0x1_0100, 0, 1, 0xbf80_0000_0000_0000, 0, 0, u64::from(token)],
                        Kind::Ped => vec![key, q[0], q[1], f(p[3]), 0, 1, 0, 0, 0, 1, 0, 0, u64::from(token)],
                    };
                    let mut holder = [0u64; 4];
                    let made = with_program(image, maker.native, || {
                        let r = call(image + if kind == Kind::Vehicle { CREATE_VEHICLE } else { CREATE_PED }, &cells);
                        let task = r[0] as usize;
                        if task != 0 {
                            let pin: extern "C" fn(*mut u64, u64) = std::mem::transmute(image + TASK_PIN);
                            pin(holder.as_mut_ptr(), task as u64);
                        }
                        task
                    });
                    let task = made.unwrap_or(0);
                    let header = super::read_u64(task).unwrap_or(0) as usize;
                    let typed = (maker.native..maker.native + 0x400_0000).contains(&header);
                    tracing::info!("stretch: {step}: task {task:#x} pin {:#x}, its type in the Native module {typed}", holder[0]);
                    if task == 0 || holder[0] as u32 == 0 || !typed {
                        continue;
                    }
                    st.made.push(Made { kind, name: (*model).to_owned(), model: key, task, holder, since: now, entity: [0; 2], done: false, last: [0.0; 3] });
                }
                ["view", from, look] => {
                    let (a, b) = (nums(from), nums(look));
                    if a.len() == 3 && b.len() == 3 && a.iter().chain(&b).all(|v| v.is_finite()) {
                        let ok = super::cam_point(image, s, [a[0], a[1], a[2]], [b[0], b[1], b[2]], 46.0);
                        tracing::info!("stretch: {step}: camera {ok}");
                    }
                }
                ["slide", model, at, offset, rest @ ..] if st.slide.is_none() => {
                    let Ok(heading) = rest.first().copied().unwrap_or("0").parse::<f32>() else { continue };
                    if !heading.is_finite() || rest.len() > 1 { continue; }
                    let (Some(key), Ok(metres)) = (super::hexnum(model), offset.parse::<f32>()) else { continue };
                    let pos = nums(at);
                    if pos.len() != 3 || !pos.iter().all(|v| v.is_finite()) || !(0.1..=50.0).contains(&metres.abs())
                        || key == 0 || call(image + super::IS_MODEL_IN_CDIMAGE, &[key])[0] & 255 == 0 {
                        tracing::warn!("stretch: {step}: unavailable");
                        continue;
                    }
                    let origin = [pos[0], pos[1], pos[2]];
                    let until = now + 48_000;
                    s.props.push(Prop::new(key, origin, heading, true, None, until, now));
                    st.slide = Some(Slide { key, origin, metres, heading, start: now, until, handle: None, next_sample: now, next_probe: 5_000 });
                    tracing::info!("slide: {key:#x} requested at {origin:?}, travel {metres} m");
                }
                ["obj", model, at, rest @ ..] => {
                    let p = nums(at);
                    if p.len() < 4 {
                        continue;
                    }
                    // The port survey records building keys without model names.
                    let key = if model.starts_with("0x") {
                        let Some(key) = super::hexnum(model) else { continue };
                        if key == 0 || call(image + super::IS_MODEL_IN_CDIMAGE, &[key])[0] & 255 == 0 {
                            tracing::warn!("stretch: {step}: unavailable");
                            continue;
                        }
                        key
                    } else {
                        mm3(&model.to_ascii_lowercase())
                    };
                    s.props.push(Prop::new(key, [p[0], p[1], p[2]], p[3], !rest.contains(&"snap"), None, u64::MAX, now));
                    tracing::info!("stretch: {step}: asked as a test prop (box {:?})", dims(image, key));
                }
                ["attach", model, n, off, rest @ ..] => {
                    let key = mm3(&model.to_ascii_lowercase());
                    let child = s.props.iter().find(|p| p.model == key && p.entity != [0; 2]).map(|p| p.entity);
                    let parent = n.parse().ok().and_then(|n| entity_of(&st.made, Kind::Vehicle, n));
                    let o = nums(off);
                    match (child, parent, o.len() >= 3) {
                        (Some(c), Some(v), true) => {
                            call(image + FREEZE, &[c[0], c[1], 0]);
                            let oq = place([o[0], o[1], o[2]]);
                            let collide = u64::from(rest.contains(&"collide"));
                            call(image + ATTACH, &[c[0], c[1], v[0], v[1], 0, oq[0], oq[1], 0, 0, 0, 0, collide, 0, 2]);
                            let on = call(image + IS_ATTACHED, &[c[0], c[1]])[0] & 0xff;
                            tracing::info!("stretch: {step}: attached {on} (collision {collide})");
                        }
                        _ => tracing::warn!("stretch: {step}: object {child:x?} or vehicle {parent:x?} not there"),
                    }
                }
                ["drive", n] => match n.parse().ok().and_then(|n| entity_of(&st.made, Kind::Vehicle, n)) {
                    Some(v) => {
                        call(image + INTO_VEHICLE, &[me[0], me[1], v[0], v[1], u64::from(u32::MAX)]);
                        call(image + ENGINE_ON, &[v[0], v[1], 1, 1, 0]);
                        tracing::info!("stretch: {step}: the player put in the driver's seat");
                    }
                    None => tracing::warn!("stretch: {step}: no such vehicle"),
                },
                ["put", at] => {
                    let p = nums(at);
                    if p.len() >= 3 {
                        let q = place([p[0], p[1], p[2]]);
                        call(image + REQUEST_COLLISION, &[q[0], q[1]]);
                        call(image + SET_COORDS, &[me[0], me[1], q[0], q[1], 0, 0, 0, 0, 0]);
                        if let Some(h) = p.get(3) {
                            call(image + SET_HEADING, &[me[0], me[1], u64::from(h.to_bits())]);
                        }
                        tracing::info!("stretch: {step}: the player put there");
                    }
                }
                // Every pool entity within r m of the player, as
                // LARP_ROOMS_NEAR logs them (label w<world s>; nearnames.py).
                ["near", r] => {
                    let r: f32 = r.trim().parse().unwrap_or(12.0);
                    let at = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
                    if super::POOLS.lock().unwrap_or_else(|e| e.into_inner()).is_empty() {
                        super::census(image);
                    }
                    super::near(image, at, r, &format!("w{}", world / 1000));
                }
                // Every person of the ped pool within r m of the player:
                // model key, place, heading-free, scenario use (who is staff?).
                ["census", r] => {
                    let r: f32 = r.trim().parse().unwrap_or(20.0);
                    let at = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
                    let people = super::people_within(image, at, r);
                    let health = call(image + super::GET_ENTITY_HEALTH, &me)[0] as i32;
                    tracing::info!("stretch census: {} people within {r} m of ({:.2} {:.2} {:.2}), the player left out, player health {health}", people.len(), at[0], at[1], at[2]);
                    for (h, model, p) in people {
                        let scen = call(image + USING_SCENARIO, &[h[0], h[1]])[0] & 0xff;
                        let mission = call(image + IS_MISSION_ENTITY, &[h[0], h[1]])[0] & 0xff;
                        let script = call(image + ENTITY_SCRIPT, &[h[0], h[1]])[0] as u32;
                        let group = call(image + super::palmer::GET_REL, &h)[0] as u32;
                        let fighting = call(image + super::palmer::IN_COMBAT, &[h[0], h[1], me[0], me[1]])[0] & 255;
                        tracing::info!("stretch census: model {model:#018x} at ({:.2} {:.2} {:.2}) scenario {scen} mission {mission} script {script:08x} group {group:08x} fighting_owner {fighting}", p[0], p[1], p[2]);
                    }
                }
                ["releaseped", n] => {
                    let Some(m) = n.parse::<usize>().ok().and_then(|n| st.made.iter_mut()
                        .filter(|m| m.kind == Kind::Ped && m.entity != [0; 2]).nth(n)) else { continue };
                    let mut h = m.entity;
                    if h != me && call(image + DOES_EXIST, &h)[0] & 255 != 0
                        && call(image + super::GET_ENTITY_MODEL, &h)[0] == m.model {
                        call(image + RELEASE_PED, &[h.as_mut_ptr() as u64]);
                        m.entity = [0; 2];
                        tracing::info!("stretch: {step}: released test ped {}", m.name);
                    }
                }
                ["keep", n] => match n.parse().ok().and_then(|n| entity_of(&st.made, Kind::Ped, n)) {
                    Some(e) => {
                        call(image + BLOCK_EVENTS, &[e[0], e[1], 1]);
                        call(image + KEEP_TASK, &[e[0], e[1], 1]);
                        call(image + FLEE_ATTRIBUTES, &[e[0], e[1], 0, 0]);
                        tracing::info!("stretch: {step}: events blocked, task kept, flee attributes off");
                    }
                    None => tracing::warn!("stretch: {step}: no such ped"),
                },
                ["scen", n, name] => match n.parse().ok().and_then(|n| entity_of(&st.made, Kind::Ped, n)) {
                    Some(e) => {
                        let h = joaat(name);
                        call(image + SCENARIO_IN_PLACE, &[e[0], e[1], u64::from(h), 0, 1, 0, f(-1.0), 0]);
                        tracing::info!("stretch: {step}: scenario {name} ({h:08x}) asked");
                    }
                    None => tracing::warn!("stretch: {step}: no such ped"),
                },
                ["stand", n] => {
                    if let Some(e) = n.parse().ok().and_then(|n| entity_of(&st.made, Kind::Ped, n)) {
                        call(image + STAND_STILL, &[e[0], e[1], u64::from(u32::MAX)]);
                        tracing::info!("stretch: {step}: stand still asked");
                    }
                }
                ["look"] => {
                    st.next_look = 0;
                    // (Also with nothing made: where he is and which way he faces.)
                    let p = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
                    let h = f32::from_bits(call(image + GET_HEADING, &[me[0], me[1]])[0] as u32).to_degrees();
                    tracing::info!("stretch look: player ({:.2} {:.2} {:.2}) heading {h:.0}; scenario {}", p[0], p[1], p[2], call(image + USING_SCENARIO, &[me[0], me[1], 0])[0] & 0xff);
                }
                ["garages"] => {
                    let inventory = call(image + Addr(0x3e8_a2d0), &[me[0], me[1]])[0] as u32;
                    for w in crate::shopentry::WAYS.iter().filter(|w| !crate::shopentry::is_home(w) && crate::shopentry::owned(w.key)) {
                        tracing::info!("stretch garages: {} ({:08x}): spots and parked {:?}", w.name, w.key, crate::shopphone::garage_info(image, inventory, w.key, false));
                    }
                }
                ["cars", r] => {
                    let r: f32 = r.trim().parse().unwrap_or(15.0);
                    let at = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
                    let cars = super::vehicles_near(image, at, r);
                    tracing::info!("stretch cars: {} vehicles within {r} m of ({:.2} {:.2} {:.2})", cars.len(), at[0], at[1], at[2]);
                    for (model, p, e) in cars {
                        let mut h = [0u64; 2];
                        let handle: extern "C" fn(usize, *mut u64, i32) = std::mem::transmute(image + super::ENTITY_HANDLE);
                        handle(e, h.as_mut_ptr(), 2);
                        let heading = if h != [0; 2] { f32::from_bits(call(image + GET_HEADING, &[h[0], h[1]])[0] as u32) } else { f32::NAN };
                        let d = dims(image, model);
                        // The box's four floor corners in the world (x right, y forward of the car).
                        let cover = d.map(|(lo, hi)| {
                            let (s, c) = heading.sin_cos();
                            let pts = [(lo[0], lo[1]), (lo[0], hi[1]), (hi[0], lo[1]), (hi[0], hi[1])].map(|(x, y)| (p[0] + x * c - y * s, p[1] + x * s + y * c));
                            let (xs, ys): (Vec<f32>, Vec<f32>) = pts.iter().copied().unzip();
                            (xs.iter().copied().fold(f32::MAX, f32::min), xs.iter().copied().fold(f32::MIN, f32::max), ys.iter().copied().fold(f32::MAX, f32::min), ys.iter().copied().fold(f32::MIN, f32::max))
                        });
                        tracing::info!("stretch cars: model {model:#018x} at ({:.2} {:.2} {:.2}) heading {:.1} deg, box {d:?}, covers x {:?} y {:?}", p[0], p[1], p[2], heading.to_degrees(), cover.map(|c| (c.0, c.1)), cover.map(|c| (c.2, c.3)));
                    }
                }
                ["dims", list] => {
                    for name in list.split(',') {
                        let label = name.trim().to_ascii_lowercase();
                        let key = if label.starts_with("0x") {
                            let Some(key) = super::hexnum(&label) else { continue };
                            key
                        } else {
                            mm3(&label)
                        };
                        let have = call(image + super::IS_MODEL_IN_CDIMAGE, &[key])[0] & 0xff;
                        let object = call(image + super::IS_MODEL_AN_OBJECT, &[key])[0] & 0xff;
                        let d = super::measured_box(image, key, 500.0);
                        let size = d.map(|(lo, hi)| [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]]);
                        tracing::info!("stretch dims: {} in image {have}: box {d:?} size {size:?} object {object}", name.trim());
                    }
                }
                // The player put on top of a made object, on the first surface
                // a ray from above meets at its middle (none: the box's top).
                ["puton", model] => {
                    let key = mm3(&model.to_ascii_lowercase());
                    let Some(p) = s.props.iter().find(|p| p.model == key && p.entity != [0; 2]) else {
                        tracing::warn!("stretch: {step}: no such object made");
                        continue;
                    };
                    let at = unplace(&call(image + GET_COORDS, &[p.entity[0], p.entity[1], 1]));
                    // (No box known: from 200 m up. Run 540: the cruise ship's box read none and a
                    // ray from 35 m started inside its hull.)
                    let (lo, hi) = dims(image, key).unwrap_or(([0.0; 3], [0.0, 0.0, 195.0]));
                    let top = at[2] + hi[2] + 5.0;
                    let hit = super::ray(image, [at[0], at[1], top], [at[0], at[1], at[2] + lo[2] - 5.0], 0xffff_ffff);
                    let z = hit.map_or(at[2] + hi[2] + 1.0, |h| h.1[2] + 1.2);
                    tracing::info!("stretch: {step}: object at ({:.2} {:.2} {:.2}), box z {:.2}..{:.2}; a ray down from {top:.2} met {:?}; the player put at z {z:.2}", at[0], at[1], at[2], lo[2], hi[2], hit.map(|h| h.1));
                    let q = place([at[0], at[1], z]);
                    call(image + REQUEST_COLLISION, &[q[0], q[1]]);
                    call(image + SET_COORDS, &[me[0], me[1], q[0], q[1], 0, 0, 0, 0, 0]);
                }
                // A map of vehicle n's walkable surfaces: rays straight down on
                // a grid in its own frame (forward, right; `step` m apart,
                // over its model box); each the hit's height above its origin.
                ["deck", n, rest @ ..] => {
                    let Some((v, model)) = n.parse().ok().and_then(|n: usize| st.made.iter().filter(|m| m.kind == Kind::Vehicle && m.entity != [0; 2]).nth(n)).map(|m| (m.entity, m.model)) else {
                        tracing::warn!("stretch: {step}: no such vehicle");
                        continue;
                    };
                    let step_m: f32 = rest.first().and_then(|s| s.parse().ok()).unwrap_or(1.0f32).max(0.25);
                    // `deck:n:step:flags`: the shape test's flags (default all;
                    // 2 = vehicles only).
                    let flags: u64 = rest.get(1).and_then(|s| s.parse().ok()).unwrap_or(0xffff_ffff);
                    let o = unplace(&call(image + GET_COORDS, &[v[0], v[1], 1]));
                    let h = f32::from_bits(call(image + GET_HEADING, &[v[0], v[1]])[0] as u32);
                    let (fw, rt) = ([-h.sin(), h.cos()], [h.cos(), h.sin()]);
                    let (lo, hi) = dims(image, model).unwrap_or(([-4.0, -14.0, -2.0], [4.0, 14.0, 10.0]));
                    tracing::info!("stretch deck {n}: origin ({:.2} {:.2} {:.2}) heading {:.1} deg; box {lo:?} {hi:?}; rows forward {:.1}..{:.1}, columns right {:.1}..{:.1}, {step_m} m apart; heights above the origin ('.' nothing met)", o[0], o[1], o[2], h.to_degrees(), lo[1], hi[1], lo[0], hi[0]);
                    let mut f = (hi[1] / step_m).floor() * step_m;
                    while f >= lo[1] {
                        let mut cells = Vec::new();
                        let mut r = (lo[0] / step_m).ceil() * step_m;
                        while r <= hi[0] {
                            let (x, y) = (o[0] + fw[0] * f + rt[0] * r, o[1] + fw[1] * f + rt[1] * r);
                            // The first surface met and the next one under it (the
                            // floor under a roof).
                            let hit = super::ray(image, [x, y, o[2] + hi[2] + 1.0], [x, y, o[2] + lo[2]], flags);
                            let under = hit.and_then(|(_, e)| super::ray(image, [x, y, e[2] - 0.15], [x, y, o[2] + lo[2]], flags));
                            cells.push(match (hit, under) {
                                (None, _) => "        .".to_owned(),
                                (Some((_, e)), None) => format!("{:9.1}", e[2] - o[2]),
                                (Some((_, e)), Some((_, u))) => format!("{:>9}", format!("{:.1}/{:.1}", e[2] - o[2], u[2] - o[2])),
                            });
                            r += step_m;
                        }
                        tracing::info!("stretch deck {n}: forward {f:+5.1}: {}", cells.join(" "));
                        f -= step_m;
                    }
                }
                // A berth for a big boat at x,y: the water's height, the depth
                // under it, how far the first solid thing is in 16 directions
                // (0 north, counter-clockwise, 22.5 degrees apart) at 1 m and
                // 3 m over the water, and the vehicles within 60 m.
                ["berth", at] => {
                    let p = nums(at);
                    if p.len() < 2 {
                        continue;
                    }
                    let mut wh = [0u64; 2];
                    let q = place([p[0], p[1], 10.0]);
                    let water = call(image + WATER_HEIGHT, &[q[0], q[1], wh.as_mut_ptr() as u64])[0] & 0xff != 0;
                    let w = if water { f32::from_bits(wh[0] as u32) } else { 0.0 };
                    let floor = super::ray(image, [p[0], p[1], w - 0.1], [p[0], p[1], w - 80.0], 1).map(|(_, e)| e[2]);
                    let around = |up: f32| -> String {
                        (0..16)
                            .map(|k| {
                                let a = (k as f32 * 22.5).to_radians();
                                let d = [-a.sin(), a.cos()];
                                super::ray(image, [p[0], p[1], w + up], [p[0] + d[0] * 40.0, p[1] + d[1] * 40.0, w + up], 0xffff_ffff).map_or_else(|| "  -".to_owned(), |(l, _)| format!("{l:4.1}"))
                            })
                            .collect::<Vec<_>>()
                            .join(" ")
                    };
                    let boats: Vec<String> = super::vehicles_near(image, [p[0], p[1], w], 60.0).iter().map(|(m, at, _)| format!("{m:#x} ({:.1} {:.1} {:.1})", at[0], at[1], at[2])).collect();
                    tracing::info!("stretch berth ({:.2} {:.2}): water {water} at {w:.2}; the floor under it {floor:?} (depth {:?}); vehicles within 60 m: {}", p[0], p[1], floor.map(|z| w - z), if boats.is_empty() { "none".to_owned() } else { boats.join(", ") });
                    tracing::info!("stretch berth ({:.2} {:.2}): first hit, m, at 1 m over the water: {}", p[0], p[1], around(1.0));
                    tracing::info!("stretch berth ({:.2} {:.2}): first hit, m, at 3 m over the water: {}", p[0], p[1], around(3.0));
                }
                // Ped n attached to vehicle n at forward,right,up (m, its frame),
                // turned by h degrees from its bow (ATTACH_ENTITY_TO_ENTITY as
                // a ped: the fourth flag).
                ["pattach", pn, vn, off] => {
                    let ped = pn.parse().ok().and_then(|n| entity_of(&st.made, Kind::Ped, n));
                    let veh = vn.parse().ok().and_then(|n| entity_of(&st.made, Kind::Vehicle, n));
                    let o = nums(off);
                    match (ped, veh, o.len() >= 3) {
                        (Some(c), Some(v), true) => {
                            let oq = place([o[1], o[0], o[2]]);
                            let rq = place([0.0, 0.0, o.get(3).copied().unwrap_or(0.0)]);
                            call(image + ATTACH, &[c[0], c[1], v[0], v[1], 0, oq[0], oq[1], rq[0], rq[1], 0, 0, 0, 1, 2]);
                            let on = call(image + IS_ATTACHED, &[c[0], c[1]])[0] & 0xff;
                            tracing::info!("stretch: {step}: attached {on}");
                        }
                        _ => tracing::warn!("stretch: {step}: ped {ped:x?} or vehicle {veh:x?} not there"),
                    }
                }
                // Ped n put at forward,right,up of vehicle n on every tick from
                // now (no attachment), facing the bow turned by h degrees.
                ["follow", pn, vn, off] => {
                    let o = nums(off);
                    if let (Ok(p), Ok(v), true) = (pn.parse::<usize>(), vn.parse::<usize>(), o.len() >= 3) {
                        st.follow.push((p, v, [o[0], o[1], o[2]], o.get(3).copied().unwrap_or(0.0)));
                        tracing::info!("stretch: {step}: the ped follows the vehicle");
                    }
                }
                // `rig:<veh n>:<obj model>:<turn deg>:<z>`: the cruise ship rig on.
                ["rig", vn, model, turn, z] => {
                    let key = mm3(&model.to_ascii_lowercase());
                    let ship = s.props.iter().find(|p| p.model == key && p.entity != [0; 2]).map(|p| p.entity);
                    let boat = vn.parse().ok().and_then(|n| entity_of(&st.made, Kind::Vehicle, n));
                    match (boat, ship) {
                        (Some(b), Some(sh)) => {
                            call(image + FREEZE, &[sh[0], sh[1], 1]);
                            *RIG.lock().unwrap_or_else(|e| e.into_inner()) = Some(Rig { boat: b, ship: sh, offset: [0.0; 2], turn: turn.parse().unwrap_or(90.0), z: z.parse().unwrap_or(0.0), next: 0, next_log: 0, moves: 0, plate: None, walk: None, rooms: Vec::new(), push: 0.0, last: None, carried: 0, log_every: 1000 });
                            tracing::info!("stretch: {step}: rig on");
                        }
                        _ => tracing::warn!("stretch: {step}: boat {boat:x?} or ship {ship:x?} not there"),
                    }
                }
                // `rigplate:<obj model>:<z>`: a made object (an invisible deck
                // plate) put with the rig's ship at that z; the player, standing
                // on it, is moved by the boat's travel; he is shown again.
                ["rigplate", model, z] => {
                    let key = mm3(&model.to_ascii_lowercase());
                    let plate = s.props.iter().find(|p| p.model == key && p.entity != [0; 2]).map(|p| p.entity);
                    let mut rig = RIG.lock().unwrap_or_else(|e| e.into_inner());
                    match (rig.as_mut(), plate) {
                        (Some(r), Some(pl)) => {
                            call(image + FREEZE, &[pl[0], pl[1], 1]);
                            r.plate = Some((pl, z.parse().unwrap_or(28.0), me));
                            call(image + SET_VISIBLE, &[me[0], me[1], 1]);
                            tracing::info!("stretch: {step}: the plate goes with the ship");
                        }
                        _ => tracing::warn!("stretch: {step}: no rig or no such object"),
                    }
                }
                // `push:<m/s>`: the rig's boat kept at that speed (nobody drives it).
                ["push", v] => {
                    if let Some(r) = RIG.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                        r.push = v.parse().unwrap_or(0.0);
                        tracing::info!("stretch: {step}: the boat pushed at {} m/s", r.push);
                    }
                }
                ["rigoff"] => {
                    *RIG.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    tracing::info!("stretch: rig off");
                }
                // `hide:<veh n>`: the vehicle drawn no more (it still drives).
                ["hide", vn] => {
                    if let Some(v) = vn.parse().ok().and_then(|n| entity_of(&st.made, Kind::Vehicle, n)) {
                        call(image + SET_VISIBLE, &[v[0], v[1], 0]);
                        call(image + SET_VISIBLE, &[me[0], me[1], 0]);
                        tracing::info!("stretch: {step}: the vehicle and the player hidden");
                    }
                }
                // `chase:<veh n>:<right>,<fwd>,<up>:<look fwd>,<look up>[:world]`: the
                // script camera attached to the vehicle at that offset (in its frame,
                // or the world's), looking at a point of it.
                ["chase", vn, off, look, rest @ ..] => {
                    let o = nums(off);
                    let l = nums(look);
                    let Some(v) = vn.parse().ok().and_then(|n| entity_of(&st.made, Kind::Vehicle, n)) else { continue };
                    if o.len() < 3 || l.len() < 2 {
                        continue;
                    }
                    let at = unplace(&call(image + GET_COORDS, &[v[0], v[1], 1]));
                    let ok = super::cam_point(image, s, [at[0] + o[0], at[1] + o[1], at[2] + o[2]], at, 55.0);
                    if ok {
                        let rel = u64::from(!rest.contains(&"world"));
                        let oq = place([o[0], o[1], o[2]]);
                        call(image + ATTACH_CAM, &[s.cam as u32 as u64, v[0], v[1], oq[0], oq[1], rel]);
                        let lq = place([0.0, l[0], l[1]]);
                        call(image + POINT_CAM_AT_ENTITY, &[s.cam as u32 as u64, v[0], v[1], lq[0], lq[1], 1]);
                    }
                    tracing::info!("stretch: {step}: camera {ok}, attached (relative {})", !rest.contains(&"world"));
                }
                // The player's item interaction (a gym piece's exercise): is one
                // running, its state, the entity it uses.
                ["itask"] => {
                    let running = call(image + ITEM_RUNNING, &[me[0], me[1], 0])[0] & 0xff;
                    let state = call(image + ITEM_STATE, &[me[0], me[1]])[0] as i32;
                    let e = call(image + ITEM_ENTITY, &[me[0], me[1], 0]);
                    let what = if e[0] != 0 { format!("model {:#x}", call(image + super::GET_ENTITY_MODEL, &[e[0], e[1]])[0]) } else { "none".to_owned() };
                    let p = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
                    tracing::info!("stretch itask: item interaction running {running}, state {state}, entity {what}; player ({:.2} {:.2} {:.2})", p[0], p[1], p[2]);
                }
                // CLEAR_PED_TASKS (ped 2, bool, any) on the player; `cleartask:now`
                // CLEAR_PED_TASKS_IMMEDIATELY (ped 2, bool, bool).
                ["cleartask", rest @ ..] => {
                    if rest.contains(&"now") {
                        call(image + CLEAR_NOW, &[me[0], me[1], 0, 0]);
                    } else {
                        call(image + CLEAR_TASKS, &[me[0], me[1], 0, 0]);
                    }
                    tracing::info!("stretch: {step}: the player's tasks cleared");
                }
                // `invis:<obj model>`: a made object drawn no more (its collision
                // stays: a deck plate nobody sees).
                ["invis", model] => {
                    let key = mm3(&model.to_ascii_lowercase());
                    if let Some(p) = s.props.iter().find(|p| p.model == key && p.entity != [0; 2]) {
                        call(image + SET_VISIBLE, &[p.entity[0], p.entity[1], 0]);
                        tracing::info!("stretch: {step}: hidden");
                    }
                }
                // `behind:<veh n>:<back>,<up>:<look ahead>,<look up>`: the script
                // camera kept behind the vehicle by its heading (attached with a
                // world offset worked out again on every tick, so its pitch never
                // swings the camera: run 659's relative attach dipped under water).
                ["behind", vn, off, look] => {
                    let o = nums(off);
                    let l = nums(look);
                    let Some(v) = vn.parse().ok().and_then(|n| entity_of(&st.made, Kind::Vehicle, n)) else { continue };
                    if o.len() < 2 || l.len() < 2 {
                        continue;
                    }
                    let at = unplace(&call(image + GET_COORDS, &[v[0], v[1], 1]));
                    if super::cam_point(image, s, [at[0], at[1] - o[0], at[2] + o[1]], at, 55.0) {
                        *FOLLOW.lock().unwrap_or_else(|e| e.into_inner()) = Some((v, o[0], o[1], l[0], l[1]));
                    }
                    tracing::info!("stretch: {step}: camera behind the vehicle on");
                }
                ["chaseoff"] => {
                    *FOLLOW.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    super::cam_off(image, s);
                    tracing::info!("stretch: chase camera off");
                }
                _ => tracing::warn!("stretch: step {step:?} not understood"),
            }
        }
        if let Some(slide) = &mut st.slide {
            if !slide.advance(image, s, now) {
                st.slide = None;
            }
        }
        if let Some((v, back, up, ahead, lup)) = *FOLLOW.lock().unwrap_or_else(|e| e.into_inner()) {
            if s.cam != 0 && call(image + DOES_EXIST, &[v[0], v[1]])[0] & 0xff != 0 {
                let h = f32::from_bits(call(image + GET_HEADING, &[v[0], v[1]])[0] as u32);
                let fw = [-h.sin(), h.cos()];
                let oq = place([-fw[0] * back, -fw[1] * back, up]);
                call(image + ATTACH_CAM, &[s.cam as u32 as u64, v[0], v[1], oq[0], oq[1], 0]);
                let lq = place([fw[0] * ahead, fw[1] * ahead, lup]);
                call(image + POINT_CAM_AT_ENTITY, &[s.cam as u32 as u64, v[0], v[1], lq[0], lq[1], 0]);
            }
        }
        for &(pn, vn, off, turn) in &st.follow {
            let (Some(p), Some(v)) = (entity_of_made(&st.made, Kind::Ped, pn), entity_of_made(&st.made, Kind::Vehicle, vn)) else { continue };
            let o = unplace(&call(image + GET_COORDS, &[v[0], v[1], 1]));
            let h = f32::from_bits(call(image + GET_HEADING, &[v[0], v[1]])[0] as u32);
            let (fw, rt) = ([-h.sin(), h.cos()], [h.cos(), h.sin()]);
            let at = [o[0] + fw[0] * off[0] + rt[0] * off[1], o[1] + fw[1] * off[0] + rt[1] * off[1], o[2] + off[2]];
            let q = place(at);
            call(image + SET_COORDS_NO_OFFSET, &[p[0], p[1], q[0], q[1], 0, 0, 0, 0]);
            call(image + SET_HEADING, &[p[0], p[1], u64::from((h.to_degrees() + turn).rem_euclid(360.0).to_bits())]);
        }
        // Once a second while anything made here exists: where everything is.
        if (!st.made.is_empty() || s.props.iter().any(|p| p.room.is_none() && p.extra.is_none())) && now >= st.next_look {
            st.next_look = now + 1000;
            let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
            let mut wh = [0u64; 2];
            let pq = place(pos);
            let water = call(image + WATER_HEIGHT, &[pq[0], pq[1], wh.as_mut_ptr() as u64])[0] & 0xff != 0;
            let mut parts = vec![format!("player ({:.2} {:.2} {:.2}) in water {} (water height {} {:.2})", pos[0], pos[1], pos[2], call(image + IN_WATER, &[me[0], me[1]])[0] & 0xff, water, f32::from_bits(wh[0] as u32))];
            for (i, m) in st.made.iter_mut().enumerate().filter(|(_, m)| m.entity != [0; 2]) {
                let e = m.entity;
                if call(image + DOES_EXIST, &[e[0], e[1]])[0] & 0xff == 0 {
                    parts.push(format!("{i} {} gone", m.name));
                    continue;
                }
                let at = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
                let v = f32::from_bits(call(image + SPEED, &[e[0], e[1]])[0] as u32);
                let moved = super::dist(at, m.last);
                m.last = at;
                let extra = if m.kind == Kind::Ped {
                    format!(" scenario {} attached {}", call(image + USING_SCENARIO, &[e[0], e[1], 0])[0] & 0xff, call(image + IS_ATTACHED, &[e[0], e[1]])[0] & 0xff)
                } else {
                    format!(" heading {:.1}", f32::from_bits(call(image + GET_HEADING, &[e[0], e[1]])[0] as u32).to_degrees())
                };
                parts.push(format!("{i} {} ({:.2} {:.2} {:.2}) speed {v:.2} moved {moved:.2}{extra}", m.name, at[0], at[1], at[2]));
            }
            for p in s.props.iter().filter(|p| p.room.is_none() && p.extra.is_none() && p.entity != [0; 2]) {
                let at = unplace(&call(image + GET_COORDS, &[p.entity[0], p.entity[1], 1]));
                parts.push(format!("obj {:#x} ({:.2} {:.2} {:.2}) attached {}", p.model, at[0], at[1], at[2], call(image + IS_ATTACHED, &[p.entity[0], p.entity[1]])[0] & 0xff));
            }
            parts.push(format!("script entity table {:?}", script_pool(image)));
            tracing::info!("stretch look: {}", parts.join("; "));
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn movement_has_two_holds_and_returns_to_origin() {
        let a = [1.0, 2.0, 3.0];
        for (ms, x) in [(0, 1.0), (10_000, 1.0), (15_000, 4.0), (20_000, 7.0), (29_999, 7.0), (35_000, 4.0), (45_000, 1.0)] {
            assert_eq!(super::slide_position(a, 6.0, ms), [x, 2.0, 3.0]);
        }
    }

    #[test]
    fn scenario_names_hash_as_the_scripts_list_them() {
        // script_hashes.tsv: 6953FE3C ss_21_smoke_shop_clerk_1, 4CD31C35 wander.
        assert_eq!(super::joaat("ss_21_smoke_shop_clerk_1"), 0x6953_fe3c);
        assert_eq!(super::joaat("wander"), 0x4cd3_1c35);
    }
}
