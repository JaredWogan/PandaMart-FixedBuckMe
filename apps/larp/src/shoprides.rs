//! The two transport services share a booking. It belongs to the player
//! and save who requested it. The maker thread owns all spawned entities.
use super::{
    DOES_ENTITY_EXIST, GET_ENTITY_COORDS, GET_ENTITY_MODEL, GET_INTERIOR_FROM_ENTITY, SET_ENTITY_AS_MISSION_ENTITY, THREAD_ID, air, call, lottest, mm3, place, unplace,
};
use crate::modaddr::Addr;
use crate::shopprompt::{self, Source};
use larp_hle::settings::shop as menu;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

type Pos = [f32; 3];
type Entity = [u64; 2];
const CAR: u32 = 0x5254_0001;
const AIR: u32 = 0x5254_0002;
const MODEL: &str = "schafter3";
const DRIVER: &str = "s_m_x_aa_barstaffformal_00";
const ARMORED: &str = "stockade";
const SECURITY: &str = "s_m_x_aa_privatesecurityhigh_00";
const MARKED: Addr = Addr(0x44c_0de0);
const MARKER: Addr = Addr(0x44b_e440);
const ROAD: Addr = Addr(0x445_dbe0);
const DRIVE: Addr = Addr(0x44c_9120);
const REQUEST: Addr = Addr(0x446_1060);
const READY: Addr = Addr(0x446_95e0);
const RELEASE: Addr = Addr(0x446_0770);
const ENGINE: Addr = Addr(0x4a9_3160);
const GROUND: Addr = Addr(0x4a9_4020);
const SEAT: Addr = Addr(0x4bf_8ea0);
const IN_CAR: Addr = Addr(0x4bf_5fa0);
const IN_ANY: Addr = Addr(0x4bf_5e90);
const OCCUPANT: Addr = Addr(0x4a8_5110);
const FREE: Addr = Addr(0x4a8_a720);
const LEAVE: Addr = Addr(0x44c_7440);
const BLOCK: Addr = Addr(0x4bd_5cb0);
const RELEASE_PED: Addr = Addr(0x3c1_2f70);
const RELEASE_CAR: Addr = Addr(0x3c1_3060);
const DEAD: Addr = Addr(0x4bd_0030);
const SPEED: Addr = Addr(0x3c0_a900);
const CLEAR: Addr = Addr(0x44b_d630);
const RESUME: Addr = Addr(0x4a9_58c0);
const AT_LIGHTS: Addr = Addr(0x4a8_a900);
const HANDBRAKE: Addr = Addr(0x4a9_3540);
const HALT: Addr = Addr(0x4a7_f340);
const FRONT: u64 = u32::MAX as u64;
const NONE: Entity = [0; 2];

#[derive(Clone, Copy, Debug)]
pub(super) enum Command {
    Start(Pos),
    Rescue(Pos),
    Cancel,
}
static CAR_ACTIVE: AtomicBool = AtomicBool::new(false);
static REQUESTED: Mutex<Option<(u32, u64, bool)>> = Mutex::new(None);
static TRIP: Mutex<Option<Trip>> = Mutex::new(None);

pub(super) fn is_mod_actor(ped: Entity) -> bool {
    super::staff::protected_by(&TRIP, |trip| trip.as_ref().is_some_and(|t| t.driver == ped))
}

pub(crate) fn is_ours(key: u32) -> bool {
    matches!(key, CAR | AIR)
}
pub(crate) fn rows() -> Vec<menu::Entry> {
    vec![
        menu::Entry {
            key: CAR,
            name: "Chauffeur".into(),
        },
        menu::Entry {
            key: AIR,
            name: "Helicopter pickup".into(),
        },
    ]
}

pub(crate) fn detail(key: u32) -> Option<(&'static str, &'static str)> {
    match key {
        CAR => Some((
            "The driver leaves the conversation to you. Set a waypoint, then call from the roadside. Hold Y by the car to get in.",
            MODEL,
        )),
        AIR => Some((
            "A shorter trip, weather permitting. Set a waypoint at least 100 m away. Call from open ground. Hold Y within 15 m after landing.",
            "swift",
        )),
        _ => None,
    }
}

fn current() -> Option<u32> {
    if air::active() {
        Some(AIR)
    } else if CAR_ACTIVE.load(Ordering::Acquire) {
        Some(CAR)
    } else {
        None
    }
}

pub(super) fn busy() -> bool {
    current().is_some()
}

pub(crate) fn live() -> Vec<(u32, menu::Live)> {
    let busy = current();
    [CAR, AIR]
        .map(|key| {
            let cancel = busy == Some(key);
            let button = if cancel {
                "Cancel ride"
            } else if busy.is_some() {
                "Ride in progress"
            } else if key == AIR {
                "Call helicopter"
            } else {
                "Call chauffeur"
            };
            (
                key,
                menu::Live {
                    button: Some(button.into()),
                    price: Some("No charge".into()),
                    disabled: !crate::modsave::ready() || (busy.is_some() && !cancel),
                    ..Default::default()
                },
            )
        })
        .into()
}

pub(crate) fn ask(key: u32) {
    if !is_ours(key) || !crate::modsave::ready() {
        menu::status("Wait until your game has loaded.");
        return;
    }
    let busy = current();
    if busy.is_some_and(|k| k != key) {
        menu::status("Finish your current ride first.");
        return;
    }
    let mut request = REQUESTED.lock().unwrap_or_else(|e| e.into_inner());
    if request.is_none() {
        *request = Some((key, crate::modsave::generation(), busy.is_some()));
    }
}

fn dist(a: Pos, b: Pos) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn valid(p: Pos) -> bool {
    p.iter().all(|v| v.is_finite() && v.abs() < 100_000.0)
}
fn f(x: f32) -> u64 {
    u64::from(x.to_bits())
}

/// Called only on the room maker's script thread, with the current native module.
pub(super) unsafe fn tick(image: usize, native: usize, me: Entity, now: u64) {
    let rescue = if busy() { None } else { super::rescue::order() };
    let request = REQUESTED.try_lock().ok().and_then(|mut q| q.take());
    if rescue.is_none() && request.is_none() && !busy() {
        return;
    }
    // SAFETY: the caller supplies the live game and script for this tick.
    unsafe {
        let mut car = None;
        let mut flight = None;
        if let Some((fly, to)) = rescue {
            tracing::info!("PandaMed: dispatch air {fly} home {to:.2?}");
            if fly {
                flight = Some(Command::Rescue(to));
            } else {
                car = Some(Command::Rescue(to));
            }
        } else if let Some((key, generation, cancel)) = request.filter(|r| r.1 == crate::modsave::generation()) {
            let command = if cancel && current() == Some(key) {
                Some(Command::Cancel)
            } else if cancel || current().is_some() || generation != crate::modsave::generation() {
                None
            } else if call(image + MARKED, &[])[0] & 255 == 0 {
                menu::status("Set a waypoint on the map first.");
                None
            } else {
                let to = unplace(&call(image + MARKER, &[]));
                if valid(to) {
                    Some(Command::Start(to))
                } else {
                    menu::status("Set a new waypoint on the map.");
                    None
                }
            };
            tracing::info!("transport: {key:08x} {command:?}");
            if key == AIR {
                flight = command;
            } else {
                car = command;
            }
        }
        air::tick(image, native, me, now, flight);
        if CAR_ACTIVE.load(Ordering::Acquire) || car.is_some() {
            road_tick(image, native, me, now, car);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Loading,
    Vehicle,
    Driver,
    Seating,
    Approach,
    Waiting,
    Boarding,
    Driving,
    Stopping,
    Exit,
}
struct Trip {
    client: Entity,
    car: Entity,
    driver: Entity,
    owner: u32,
    generation: u64,
    phase: Phase,
    since: u64,
    last: u64,
    pickup: Pos,
    goal: Pos,
    home_door: Option<Pos>,
    road_goal: bool,
    rescue: bool,
    spawn_curb: Option<Pos>,
    offset_pickup: Option<Pos>,
    site_since: Option<u64>,
    check_access_at: u64,
    models: bool,
    task: Option<(usize, [u64; 4])>,
    cancelled: bool,
    last_move: u64,
    progress: Pos,
    retries: u8,
}
impl Trip {
    fn models(&self) -> [&'static str; 2] {
        if self.rescue { [ARMORED, SECURITY] } else { [MODEL, DRIVER] }
    }

    fn change(&mut self, phase: Phase, now: u64) {
        self.phase = phase;
        self.since = now;
        self.last_move = now;
        self.retries = 0;
        tracing::info!("chauffeur: {phase:?}");
    }
}

pub(super) unsafe fn node(image: usize, p: Pos) -> Option<(Pos, f32)> {
    let q = place(p);
    let mut out = [0u64; 4];
    let mut heading = [0.0f32; 4];
    // SAFETY: output buffers and vector packing match the road query in shopbribes.
    let ok = unsafe { call(image + ROAD, &[q[0], q[1], out.as_mut_ptr() as u64, heading.as_mut_ptr() as u64, 1])[0] & 255 != 0 };
    let v = unplace(&out);
    (ok && valid(v) && heading[0].is_finite()).then_some((v, heading[0].to_degrees()))
}

unsafe fn belongs(image: usize, h: Entity, model: &str) -> bool {
    // SAFETY: re-check each handle after asynchronous work and before cleanup.
    unsafe { h != NONE && call(image + DOES_ENTITY_EXIST, &h)[0] & 255 != 0 && call(image + GET_ENTITY_MODEL, &h)[0] == mm3(model) }
}

unsafe fn release_models(image: usize, t: &mut Trip) {
    if std::mem::take(&mut t.models) {
        for model in t.models() {
            unsafe {
                call(image + RELEASE, &[mm3(model)]);
            }
        }
    }
}

unsafe fn finish(image: usize, t: &mut Trip) {
    // Vehicles with passengers are always handed back to traffic intact.
    unsafe {
        release_models(image, t);
        let [model, driver] = t.models();
        if belongs(image, t.driver, driver) {
            call(image + BLOCK, &[t.driver[0], t.driver[1], 0]);
            call(image + RELEASE_PED, &[t.driver.as_mut_ptr() as u64]);
        }
        if belongs(image, t.car, model) {
            call(image + RELEASE_CAR, &[t.car.as_mut_ptr() as u64]);
        }
    }
}

fn driving_style(rescue: bool, retry: bool) -> u64 {
    let style = if retry { 0x0010_4083 } else { 786603 };
    // An emergency unit can cross a clear red. Keep the vehicle and
    // pedestrian checks, including on a lane-change retry.
    if rescue { style & !0x80 } else { style }
}

unsafe fn drive(image: usize, t: &Trip, target: Pos, speed: f32) {
    let [d, e] = t.driver;
    let [v, w] = t.car;
    let q = place(target);
    // TASK_VEHICLE_DRIVE_TO_COORD uses two cells each for ped, car and target.
    // Cell 8 is retained for the legacy model parameter.
    unsafe {
        // HALT can outlive the pickup. Release the car before assigning the next leg.
        call(image + RESUME, &[v, w]);
        call(image + HANDBRAKE, &[v, w, 0]);
        call(image + ENGINE, &[v, w, 1, 1, 0]);
        // When the current lane stays blocked, retry with the game's
        // lane-changing style while keeping traffic lights and pedestrian stops.
        let style = driving_style(t.rescue, t.phase == Phase::Driving);
        call(image + DRIVE, &[d, e, v, w, q[0], q[1], f(speed), 0, mm3(t.models()[0]), style, f(4.0), f(3.0)]);
    }
}

unsafe fn stop(image: usize, t: &Trip) {
    unsafe {
        call(image + CLEAR, &[t.driver[0], t.driver[1], 1, 0]);
        call(image + HALT, &[t.car[0], t.car[1], f(5.0), 2500, 0, 0]);
    }
}

fn pickup_ok(person: Pos, road: Pos) -> bool {
    valid(person) && valid(road) && dist(person, road) < 25.0 && (person[2] - road[2]).abs() < 5.0
}

// A courtyard or rear car park can be beyond the regular chauffeur's
// range. Probe nearby roads too, keeping both the patient and unit at
// street level. Always prefer a local curb to a more distant arrival.
fn rescue_curb(from: Pos, nearest: Option<Pos>, mut find: impl FnMut(Pos) -> Option<Pos>) -> Option<Pos> {
    let suitable = |p: &Pos| valid(*p) && (from[2] - p[2]).abs() < 4.0 && dist(from, *p) <= 48.;
    if !valid(from) { return None; }
    let mut best = nearest.filter(suitable);
    if best.is_some_and(|p| dist(p, from) <= 10.) { return best; }
    for radius in [12., 28., 44.] {
        for n in 0..8 {
            let (sin, cos) = (n as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            let query = [from[0] + cos * radius, from[1] + sin * radius, from[2]];
            if let Some(candidate) = find(query).filter(suitable)
                && best.is_none_or(|old| dist(from, candidate) < dist(from, old)) {
                best = Some(candidate);
            }
        }
        if best.is_some_and(|p| dist(p, from) <= radius) { break; }
    }
    best
}

/// A stretcher may need to go around a post, dumpster or the end of a
/// fence. Check both legs of each detour, never cross a closed wall.
fn open_access(player: Pos, van: Pos, mut clear: impl FnMut(Pos, Pos) -> bool) -> bool {
    let d = dist(player, van);
    if !valid(player) || !valid(van) || d <= 12. || d > 50. || (player[2] - van[2]).abs() >= 3. {
        return false;
    }
    let dx = (van[0] - player[0]) / d;
    let dy = (van[1] - player[1]) / d;
    let a = [player[0], player[1], player[2] + 0.4];
    let b = [van[0] - dx * 4., van[1] - dy * 4., van[2] + 0.4];
    clear(a, b) || around_obstacle(a, b, clear)
}

// Use the caller's actual endpoint on both sides of the obstruction.
// At an offset stop this is the truck itself, not the near edge of the lane.
fn around_obstacle(a: Pos, b: Pos, mut clear: impl FnMut(Pos, Pos) -> bool) -> bool {
    let d = dist(a, b);
    if d < 0.01 { return false; }
    let dx = (b[0] - a[0]) / d;
    let dy = (b[1] - a[1]) / d;
    for (along, side) in [(0.75, 4.), (0.75, -4.), (0.35, 5.), (0.35, -5.)] {
        let bend = [a[0] + (b[0] - a[0]) * along - dy * side,
                    a[1] + (b[1] - a[1]) * along + dx * side,
                    a[2] + (b[2] - a[2]) * along];
        if clear(a, bend) && clear(bend, b) { return true; }
    }
    false
}

// The closest road node can be on the far side of a wide avenue. Only
// complete the short handoff at the same owned front door after a normal
// exit. A passenger leaving early or cancelling keeps full control.
fn home_handoff(player: Pos, car: Pos, speed: f32, door: Pos, booked: Pos) -> bool {
    valid(player) && valid(car) && valid(door) && door == booked
        && (0.0..1.0).contains(&speed)
        && dist(player, car) <= 8.0 && (player[2] - car[2]).abs() < 3.0
        && (4.0..=62.0).contains(&dist(player, door)) && (player[2] - door[2]).abs() < 4.0
}

unsafe fn finish_rescue(image: usize, t: &Trip, player: Pos, car: Pos, speed: f32) {
    let Some(booked) = t.home_door else { return };
    if t.cancelled || !t.rescue { return; }
    let Some((_, _, door @ [x, y, z, heading])) = crate::shop::med::destination() else { return };
    if !heading.is_finite() || !home_handoff(player, car, speed, [x, y, z], booked) {
        return;
    }
    // Only the existing exterior exit point is eligible. Never substitute
    // an unverified road node, an interior coordinate or a different floor.
    unsafe {
        if !air::handoff_clear(image, [x, y, z], t.client)
            || !crate::shopentry::return_patient(image, t.client, door) {
            tracing::info!("PandaMed: keeping curb exit, door not clear");
            return;
        }
        tracing::info!("PandaMed: requested home entrance handoff {booked:.2?} from {player:.2?}");
    }
}

fn to_site(car: Pos, pickup: Pos) -> bool {
    valid(car) && dist(car, pickup) <= 15.0 && (car[2] - pickup[2]).abs() < 5.0
}

// A wide street can keep the Stockade outside the 7 m circle for its
// entire pass. Brake just before drawing level, leaving room for HALT's
// 5 m roll without overshooting the team's deployment radius.
fn offset_brake(car: Pos, pickup: Pos, heading: f32) -> bool {
    let (sin, cos) = heading.sin_cos();
    let ahead = (pickup[1] - car[1]) * cos - (pickup[0] - car[0]) * sin;
    (-1.0..=6.0).contains(&ahead) && to_site(car, pickup)
        && to_site([car[0] - 5. * sin, car[1] + 5. * cos, car[2]], pickup)
}

// The truck can arc onto the far lane before its heading settles. Take
// an earlier clear opening only if the measured path misses the normal
// 7 m stop and the full braking roll stays within the deployment radius.
fn inbound_offset(previous: Pos, car: Pos, pickup: Pos) -> bool {
    let moved = dist(previous, car);
    if !valid(previous) || !valid(pickup) || !to_site(car, pickup)
        || !(0.5..=5.).contains(&moved) || dist(previous, pickup) <= dist(car, pickup) {
        return false;
    }
    let dx = (car[0] - previous[0]) / moved;
    let dy = (car[1] - previous[1]) / moved;
    let miss = ((pickup[1] - car[1]) * dx - (pickup[0] - car[0]) * dy).abs();
    miss >= 7. && to_site([car[0] + 5. * dx, car[1] + 5. * dy, car[2]], pickup)
}

fn offset_range(player: Pos, car: Pos, pickup: Pos) -> bool {
    valid(player) && valid(pickup) && to_site(car, pickup)
        && (car[2] - pickup[2]).abs() < 3. && (player[2] - car[2]).abs() < 3.
        && dist(player, car) <= 50.
}

// An alternate lane must be reachable on foot. Trace all the way to the
// unit with the static map/object mask, including the last few metres.
fn offset_access(player: Pos, car: Pos, pickup: Pos, clear: impl FnOnce(Pos, Pos) -> bool) -> bool {
    offset_range(player, car, pickup)
        && clear([player[0], player[1], player[2] + 0.4], [car[0], car[1], car[2] + 0.4])
}

// A divided street can send the unit away from the patient immediately.
// Only consider the already clear road node used to spawn this truck. Use
// measured motion, not the road's often-zero heading. Leave at least the
// full 5 m HALT roll inside the 15 m deployment circle in any direction.
fn leaving_curb(previous: Pos, car: Pos, pickup: Pos, spawn: Pos, elapsed: u64, speed: f32) -> bool {
    (600..=5000).contains(&elapsed) && (0.5..=6.).contains(&speed)
        && valid(previous) && valid(car) && valid(pickup) && valid(spawn)
        && dist(car, spawn) <= 5. && dist(car, pickup) > 15.
        && dist(car, pickup) >= dist(previous, pickup).max(dist(spawn, pickup)) + 1.
}

// Requery the actual road at braking, after the roll, and before carrying
// the patient. Neither a remote courtyard nor another level may use this
// shortcut. Keep the original curb booked if any of these checks fail.
fn stop_access(player: Pos, car: Pos, pickup: Pos, curb: Pos,
               find: impl FnOnce(Pos) -> Option<Pos>, mut clear: impl FnMut(Pos, Pos) -> bool) -> bool {
    if curb != pickup {
        if !valid(pickup) || !valid(curb) || !valid(player) || !valid(car)
            || dist(player, pickup) > 15. || dist(pickup, curb) > 20.
            || dist(player, curb) > 22. || dist(player, car) > 25.
            || (curb[2] - pickup[2]).abs() >= 3. || (player[2] - curb[2]).abs() >= 3.
            || (player[2] - pickup[2]).abs() >= 3. {
            return false;
        }
        let Some(road) = find(curb) else { return false };
        if !valid(road) || dist(road, curb) > 2. || (road[2] - curb[2]).abs() > 1.
            || !to_site(car, road) || (car[2] - road[2]).abs() >= 3. || (player[2] - road[2]).abs() >= 3.
            || !clear([player[0], player[1], player[2] + 0.4], [road[0], road[1], road[2] + 1.]) {
            return false;
        }
    }
    // A bollard or a planter can hide a passing lane for the entire
    // braking window. A longer carry already permits one verified bend.
    // Keep the short pickup and alternative spawn curb strictly direct.
    offset_access(player, car, curb, |a, b| clear(a, b)
        || (curb == pickup && dist(player, car) > 12. && around_obstacle(a, b, &mut clear)))
}

fn can_evac(site_since: Option<u64>, now: u64, player: Pos, car: Pos, speed: f32) -> bool {
    site_since.is_some_and(|at| now.saturating_sub(at) >= 1500)
        && valid(player) && valid(car) && dist(player, car) <= 12.0
        && (player[2] - car[2]).abs() < 3.0 && (0.0..1.0).contains(&speed)
}

unsafe fn begin(image: usize, me: Entity, now: u64, to: Pos, rescue: bool) -> Result<Trip, &'static str> {
    unsafe {
        if !crate::modsave::ready() || !super::spawn_allowed(image) || image + DRIVE == 0 || image + super::TASK_PIN == 0 || image + super::TASK_UNPIN == 0 {
            return Err("No driver is available.");
        }
        if (!rescue && call(image + GET_INTERIOR_FROM_ENTITY, &me)[0] as u32 != 0) || call(image + IN_ANY, &[me[0], me[1], 0, 0, 0])[0] & 255 != 0 {
            return Err("Go outside on foot to call a driver.");
        }
        let from = unplace(&call(image + GET_ENTITY_COORDS, &[me[0], me[1], 1]));
        let nearest = node(image, from).map(|(p, _)| p);
        let pickup = if rescue {
            let curb = rescue_curb(from, nearest, |q| node(image, q).map(|(p, _)| p));
            tracing::info!("PandaMed: patient {from:.2?}, nearest {nearest:.2?}, curb {curb:.2?}");
            curb
        } else {
            nearest.filter(|p| pickup_ok(from, *p))
        };
        let Some(pickup) = pickup else {
            return Err("Move closer to a road.");
        };
        if !valid(to) || dist(pickup, to) > 25_000.0 {
            return Err("No safe road to the destination.");
        }
        if !rescue && dist(pickup, to) < 50.0 {
            return Err("Set a waypoint at least 50 m away.");
        }
        let t = Trip {
            client: me,
            car: NONE,
            driver: NONE,
            owner: call(image + THREAD_ID, &[])[0] as u32,
            generation: crate::modsave::generation(),
            phase: Phase::Loading,
            since: now,
            last: now,
            pickup,
            goal: to,
            home_door: rescue.then_some(to),
            road_goal: false,
            rescue,
            spawn_curb: None,
            offset_pickup: None,
            site_since: None,
            check_access_at: 0,
            models: true,
            task: None,
            cancelled: false,
            last_move: now,
            progress: pickup,
            retries: 0,
        };
        for m in t.models() {
            call(image + REQUEST, &[mm3(m)]);
        }
        Ok(t)
    }
}

/// A clear lane on the same street. A missing vehicle census rejects a spawn.
unsafe fn approach(image: usize, pickup: Pos, patient: Option<Pos>) -> Option<[f32; 4]> {
    // Some streets return a zero heading. Use the road positions themselves.
    for radius in [16.0, 28.0, 42.0] {
        for i in 0..8 {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            let q = [pickup[0] + radius * a.cos(), pickup[1] + radius * a.sin(), pickup[2]];
            let Some((p, _)) = (unsafe { node(image, q) }) else { continue };
            if patient.is_some_and(|at| !valid(at) || dist(at, p) < 10.0) {
                continue;
            }
            if !(12.0..55.0).contains(&dist(p, pickup)) || (p[2] - pickup[2]).abs() > 5.0 || super::vehicle_within(image, p, 5.0) != Some(false) {
                continue;
            }
            let h = (p[0] - pickup[0]).atan2(pickup[1] - p[1]).to_degrees();
            return Some([p[0], p[1], p[2], h]);
        }
    }
    None
}

unsafe fn step(image: usize, native: usize, t: &mut Trip, now: u64) -> Option<&'static str> {
    let [m, n] = t.client;
    let [model, driver_model] = t.models();
    let elapsed = now.saturating_sub(t.since);
    // SAFETY: only the maker polls and releases its pinned creation tasks.
    unsafe {
        if let Some((task, holder)) = t.task.as_mut() {
            let Some((e, _)) = lottest::poll(image, *task, holder, t.since, now) else {
                return (elapsed > 31_000).then_some("Pickup timed out.");
            };
            t.task = None;
            if e == NONE {
                return Some("The driver is unavailable.");
            }
            if t.phase == Phase::Vehicle {
                t.car = e;
            } else {
                t.driver = e;
            }
            if t.cancelled {
                return Some("Pickup cancelled.");
            }
            if t.phase == Phase::Vehicle {
                if !belongs(image, e, model) {
                    return Some("The requested car is unavailable.");
                }
                call(image + SET_ENTITY_AS_MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                call(image + GROUND, &[e[0], e[1], 0, 0, 0]);
                let pos = unplace(&call(image + GET_ENTITY_COORDS, &[e[0], e[1], 1]));
                t.task = air::start_driver(image, native, mm3(driver_model), pos, 0.0);
                if t.task.is_none() {
                    return Some("No driver is available.");
                }
                t.change(Phase::Driver, now);
            } else {
                release_models(image, t);
                let [v, w] = t.car;
                if !belongs(image, e, driver_model) || !belongs(image, t.car, model) || call(image + FREE, &[v, w, FRONT])[0] & 255 == 0 {
                    return Some("The car is unavailable.");
                }
                if t.rescue { super::guards::make_ally(image, e); }
                call(image + BLOCK, &[e[0], e[1], 1]);
                call(image + SEAT, &[e[0], e[1], v, w, FRONT]);
                call(image + ENGINE, &[v, w, 1, 1, 0]);
                t.change(Phase::Seating, now);
            }
            return None;
        }
        if t.phase == Phase::Loading {
            if t.cancelled {
                return Some("Pickup cancelled.");
            }
            if elapsed > 15000 {
                return Some("No car is available.");
            }
            if [model, driver_model].iter().any(|m| call(image + READY, &[mm3(m)])[0] & 255 == 0) {
                return None;
            }
            let patient = t.rescue.then(|| unplace(&call(image + GET_ENTITY_COORDS, &[m, n, 1])));
            let Some(at) = approach(image, t.pickup, patient) else {
                return Some("No clear lane. Try another street.");
            };
            if t.rescue {
                let spawn = [at[0], at[1], at[2]];
                t.spawn_curb = Some(spawn);
                tracing::info!("PandaMed: armored approach from {at:.2?}, curb {:.1} m away", dist(spawn, t.pickup));
            }
            t.task = lottest::start_vehicle(image, native, mm3(model), at);
            if t.task.is_none() {
                return Some("No car is available.");
            }
            t.change(Phase::Vehicle, now);
            return None;
        }
        if !belongs(image, t.car, model) || !belongs(image, t.driver, driver_model) || call(image + DEAD, &[t.driver[0], t.driver[1], 1])[0] & 255 != 0 {
            return Some("The driver is unavailable.");
        }
        let [v, w] = t.car;
        let driver = call(image + OCCUPANT, &[v, w, FRONT]);
        if [driver[0], driver[1]] != t.driver {
            return if t.phase == Phase::Seating && elapsed < 3000 {
                None
            } else {
                Some("The driver left the car.")
            };
        }
        let seated = call(image + IN_CAR, &[m, n, v, w, 0, 0, 0])[0] & 255 != 0;
        if t.cancelled && !matches!(t.phase, Phase::Stopping | Phase::Exit) {
            stop(image, t);
            if !seated {
                return Some("Pickup cancelled.");
            }
            t.change(Phase::Stopping, now);
            return None;
        }
        let pos = unplace(&call(image + GET_ENTITY_COORDS, &[v, w, 1]));
        let player = unplace(&call(image + GET_ENTITY_COORDS, &[m, n, 1]));
        let speed = f32::from_bits(call(image + SPEED, &[v, w])[0] as u32);
        let line = |s: String| shopprompt::offer(Source::Chauffeur, Some((0.0, s)));
        let (booked, client) = (t.pickup, t.client);
        let accessible = |curb| stop_access(player, pos, booked, curb,
            |q| node(image, q).map(|(p, _)| p), |a, b| air::access_clear(image, a, b, client));
        // Stage the team off the two flanks of the stopped truck. A
        // world-axis offset puts them in the cab on east-west streets.
        if t.rescue && t.site_since.is_none() && t.phase == Phase::Waiting && (0.0..1.0).contains(&speed) {
            if t.offset_pickup.is_some_and(|curb| !accessible(curb)) {
                // Braking can roll the truck beyond the opening. Resume the
                // original route instead of stranding the patient in Waiting.
                tracing::info!("PandaMed: stop at {pos:.2?} no longer accessible, resuming booked approach");
                t.offset_pickup = None;
                t.check_access_at = now + 1000;
                drive(image, t, t.pickup, 7.0);
                t.change(Phase::Approach, now);
                return None;
            }
            if to_site(pos, t.offset_pickup.unwrap_or(t.pickup)) {
                super::rescue::road_site(pos, super::guards::heading_rad(image, t.car));
                t.site_since = Some(now);
                tracing::info!("PandaMed: armored team on scene at {pos:.2?}");
            }
        }
        if elapsed / 2000 != elapsed.saturating_sub(50) / 2000 && std::env::var_os("LARP_SHOP_WHERE").is_some() {
            tracing::info!("chauffeur: {:?} at {pos:.2?}, speed {speed:.1}, passenger {:.1} m away", t.phase, dist(player, pos));
        }
        match t.phase {
            Phase::Seating => {
                drive(image, t, t.pickup, if t.rescue { 11.0 } else { 8.0 });
                t.progress = pos;
                t.change(Phase::Approach, now);
            }
            Phase::Approach | Phase::Driving => {
                let driving = t.phase == Phase::Driving;
                if driving && !seated {
                    if t.rescue {
                        tracing::warn!("PandaMed: lost passenger after {elapsed} ms, patient {player:.2?}, {model} {pos:.2?}, speed {speed:.1}, driver still seated");
                    }
                    stop(image, t);
                    return Some("You left the car.");
                }
                if driving && !t.road_goal && dist(pos, t.goal) < 180.0 && (!t.rescue || now >= t.check_access_at) {
                    let direct = node(image, t.goal).map(|(p, _)| p);
                    let road = if t.rescue {
                        // The front door itself often has no road node. Reuse
                        // the pickup search after this district has streamed.
                        t.check_access_at = now + 750;
                        let curb = rescue_curb(t.goal, direct, |q| node(image, q).map(|(p, _)| p));
                        if let Some(p) = curb {
                            tracing::info!("PandaMed: home curb {p:.2?}, {:.1} m from main home", dist(p, t.goal));
                        }
                        curb
                    } else {
                        direct.filter(|p| dist(*p, t.goal) < 70.0)
                    };
                    if let Some(end) = road {
                        let reroute = dist(end, t.goal) > 3.0 || (end[2] - t.goal[2]).abs() > 3.0;
                        t.goal = end;
                        t.road_goal = true;
                        if reroute {
                            drive(image, t, end, 12.0);
                        }
                    } else if t.rescue && dist(pos, t.goal) < 20.0 {
                        // Stay on the street if the last leg to the door has no road.
                        stop(image, t);
                        t.change(Phase::Stopping, now);
                        return None;
                    }
                }
                let goal = if driving { t.goal } else { t.pickup };
                let left = dist(pos, goal);
                let reached = left < (if driving { 12.0 } else { 7.0 }) && (pos[2] - goal[2]).abs() < 5.0;
                if t.rescue && !driving && !reached && left <= 15. && now >= t.check_access_at {
                    let yaw = super::guards::heading_rad(image, t.car);
                    let aligned = offset_brake(pos, goal, yaw);
                    let inbound = inbound_offset(t.progress, pos, goal);
                    let brake = aligned || inbound;
                    if brake { t.check_access_at = now + 120; }
                    if brake && accessible(goal) {
                        t.offset_pickup = Some(goal);
                        tracing::info!("PandaMed: braking in offset lane at {pos:.2?}, curb {left:.1} m away");
                    } else if std::env::var_os("LARP_SHOP_WHERE").is_some() {
                        let why = if !brake { "trajectory" }
                            else if !offset_range(player, pos, goal) { "range or level" }
                            else { "no clear path" };
                        tracing::info!("PandaMed: rejected offset stop ({why}) at {pos:.2?}, previous {:.2?}, yaw {yaw:.2}, speed {speed:.1}, curb {left:.1} m, patient {player:.2?}", t.progress);
                    }
                } else if t.rescue && !driving && now >= t.check_access_at
                    && let Some(curb) = t.spawn_curb
                    && leaving_curb(t.progress, pos, goal, curb, elapsed, speed) {
                    t.check_access_at = now + 120;
                    if accessible(curb) {
                        t.offset_pickup = Some(curb);
                        tracing::info!("PandaMed: braking at approach curb {curb:.2?} from {pos:.2?}, booked curb {left:.1} m away");
                    } else if std::env::var_os("LARP_SHOP_WHERE").is_some() {
                        tracing::info!("PandaMed: rejected retreat stop at {curb:.2?} from {pos:.2?}, patient {player:.2?}");
                    }
                }
                if reached || (!driving && t.offset_pickup.is_some()) {
                    t.spawn_curb = None;
                    stop(image, t);
                    t.change(if driving { Phase::Stopping } else { Phase::Waiting }, now);
                } else {
                    let label = match (t.rescue, driving) {
                        (true, false) => "PandaMed   Armored pickup",
                        (true, true) => "PandaMed   Main home",
                        (false, false) => "Chauffeur",
                        (false, true) => "Destination",
                    };
                    line(format!("{label}   {left:.0} m"));
                    if dist(pos, t.progress) > 3.0 {
                        t.last_move = now;
                        t.progress = pos;
                        t.retries = 0;
                    }
                    let still = now.saturating_sub(t.last_move);
                    if still > 12_000 && (still > 40_000 || call(image + AT_LIGHTS, &[v, w])[0] & 255 == 0) {
                        if t.retries >= 2 {
                            stop(image, t);
                            if !driving {
                                return Some("The driver cannot reach you. Try another street.");
                            }
                            t.cancelled = true;
                            t.change(Phase::Stopping, now);
                            menu::status("The driver cannot reach your waypoint.");
                        } else {
                            drive(image, t, goal, if driving { 16.0 } else { 7.0 });
                            t.last_move = now;
                            t.retries += 1;
                        }
                    }
                    if !driving && (elapsed > 90_000 || dist(player, t.pickup) > 100.0) {
                        return Some("Pickup expired.");
                    }
                }
            }
            Phase::Waiting => {
                let d = dist(player, pos);
                if seated {
                    t.change(Phase::Boarding, now);
                } else if elapsed > 100_000 || d > 100.0 {
                    return Some("Pickup expired.");
                } else {
                    let board = if t.rescue {
                        let outside = call(image + GET_INTERIOR_FROM_ENTITY, &t.client)[0] as u32 == 0;
                        let mut near = outside && can_evac(t.site_since, now, player, pos, speed);
                        if near && let Some(curb) = t.offset_pickup {
                            near = now >= t.check_access_at && accessible(curb);
                            if now >= t.check_access_at { t.check_access_at = now + 300; }
                        }
                        // Carry across an open courtyard only when a stopped
                        // unit has a clear route. Stop the probe just before
                        // the truck so the bodywork cannot occlude the curb.
                        if outside && !near && now >= t.check_access_at
                            && t.site_since.is_some_and(|at| now.saturating_sub(at) >= 2300)
                            && d > 12. && d <= 50. && (0.0..1.0).contains(&speed)
                            && (player[2] - pos[2]).abs() < 3. {
                            t.check_access_at = now + 300;
                            // An offset truck also needs the final metres clear.
                            near = t.offset_pickup.is_none_or(|curb| accessible(curb))
                                && open_access(player, pos, |a, b| air::access_clear(image, a, b, t.client));
                            if near { tracing::info!("PandaMed: open courtyard pickup at {d:.1} m"); }
                        }
                        if near {
                            line("PandaMed   Evacuating to your main home".into());
                        } else {
                            line(format!("PandaMed   Meet the armored truck outside.   {d:.0} m"));
                        }
                        near
                    } else if d <= 10.0 && (player[2] - pos[2]).abs() < 3.0 && speed < 1.0 {
                        line("Hold Y   Ride to your waypoint".into());
                        shopprompt::pressed(Source::Chauffeur)
                    } else {
                        line(format!("Your chauffeur is waiting.   {d:.0} m"));
                        false
                    };
                    if board && call(image + IN_ANY, &[m, n, 0, 0, 0])[0] & 255 == 0 {
                        // Use the protected rear compartment when available.
                        // The front passenger seat is a last resort, as for a chauffeur.
                        let Some(seat) = [1, 2, 0].into_iter().find(|&s| call(image + FREE, &[v, w, s])[0] & 255 != 0) else {
                            return Some("No passenger seat is free.");
                        };
                        if t.rescue { tracing::info!("PandaMed: boarding {model} seat {seat} at {pos:.2?}"); }
                        call(image + SEAT, &[m, n, v, w, seat]);
                        t.change(Phase::Boarding, now);
                    }
                }
            }
            Phase::Boarding => {
                if seated {
                    if t.rescue {
                        super::rescue::onboard();
                        tracing::info!("PandaMed: armored passenger confirmed at {pos:.2?}");
                    }
                    // Road nodes can already be available at boarding, even
                    // when the map marker is below the street. For distant
                    // destinations we check again once the district loads.
                    if let Some((end, _)) = node(image, t.goal).filter(|(p, _)| {
                        if t.rescue { dist(*p, t.goal) < 12.0 && (p[2] - t.goal[2]).abs() < 4.0 } else { dist(*p, t.goal) < 70.0 && dist(*p, pos) >= 12.0 }
                    }) {
                        t.goal = end;
                        t.road_goal = true;
                    }
                    if t.rescue && dist(pos, t.goal) < 12.0 && (pos[2] - t.goal[2]).abs() < 5.0 {
                        stop(image, t);
                        t.change(Phase::Stopping, now);
                        return None;
                    }
                    drive(image, t, t.goal, 18.0);
                    t.progress = pos;
                    t.change(Phase::Driving, now);
                } else if elapsed > 3000 {
                    t.change(Phase::Waiting, now);
                }
            }
            Phase::Stopping => {
                if !seated {
                    return Some("Ride ended.");
                }
                if speed < 0.8 {
                    call(image + LEAVE, &[m, n, 0, 0]);
                    t.check_access_at = now + 150;
                    t.change(Phase::Exit, now);
                } else if elapsed > 10000 {
                    return Some("Ride ended. Get out when the car stops.");
                }
            }
            Phase::Exit => {
                if t.rescue && !t.cancelled {
                    // The vehicle-specific seat can clear a few frames before
                    // the title finishes the exit. Never move a seated player.
                    if seated || image + IN_ANY == 0 || call(image + IN_ANY, &[m, n, 0, 0, 0])[0] & 255 != 0 {
                        t.check_access_at = now + 150;
                        return (elapsed > 6000).then_some("PandaMed   Exit the truck when safe.");
                    }
                    if now < t.check_access_at { return None; }
                    finish_rescue(image, t, player, pos, speed);
                }
                if !seated || elapsed > 6000 {
                    return Some(if t.cancelled { "Ride ended." } else { "You have arrived." });
                }
            }
            _ => {}
        }
        None
    }
}

unsafe fn road_tick(image: usize, native: usize, me: Entity, now: u64, command: Option<Command>) {
    let mut trip = TRIP.lock().unwrap_or_else(|e| e.into_inner());
    if trip.as_ref().is_some_and(|t| t.generation != crate::modsave::generation()) {
        *trip = None;
        CAR_ACTIVE.store(false, Ordering::Release);
        shopprompt::offer(Source::Chauffeur, None);
    }
    // SAFETY: this is the maker thread. Discard old handles on a world change.
    unsafe {
        if let Some(Command::Start(to) | Command::Rescue(to)) = command {
            let rescue = matches!(command, Some(Command::Rescue(_)));
            match begin(image, me, now, to, rescue) {
                Ok(t) => {
                    *trip = Some(t);
                    CAR_ACTIVE.store(true, Ordering::Release);
                    menu::status(if rescue { "PandaMed Platinum   Armored unit en route." } else { "Your driver is on the way." });
                }
                Err(reason) => {
                    if rescue { tracing::warn!("PandaMed: armored dispatch failed: {reason}"); }
                    menu::status(reason);
                    return;
                }
            }
        }
        let Some(t) = trip.as_mut() else { return };
        let delta = now.saturating_sub(t.last);
        t.last = now;
        if matches!(command, Some(Command::Cancel)) {
            t.cancelled = true;
        }
        if !crate::modsave::ready() || crate::shopclock::standing() || (t.rescue && super::rescue::interrupts(image)) {
            t.since += delta;
            t.last_move += delta;
            return;
        }
        let left = t.client != me || call(image + DEAD, &[me[0], me[1], 1])[0] & 255 != 0;
        if t.rescue && !matches!(t.phase, Phase::Driving | Phase::Stopping | Phase::Exit) && !super::rescue::awaiting_road() {
            t.cancelled = true;
        }
        t.cancelled |= left;
        let result = if left && t.task.is_none() {
            Some("Ride ended.")
        } else if t.task.is_some() && t.owner != call(image + THREAD_ID, &[])[0] as u32 {
            Some("Pickup interrupted.")
        } else {
            step(image, native, t, now)
        };
        if let Some(reason) = result {
            tracing::info!("chauffeur: {:?}: {reason}", t.phase);
            finish(image, t);
            *trip = None;
            CAR_ACTIVE.store(false, Ordering::Release);
            shopprompt::offer(Source::Chauffeur, None);
            menu::status(reason);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn medical_handoff_requires_an_actual_stop_beside_the_booked_home() {
        let player = [-1074.98, -1074.47, 2.89];
        let truck = [-1072., -1075., 1.9];
        let door = [-1050.49, -1049.05, 2.06];
        assert!(home_handoff(player, truck, 0., door, door));
        assert!(!home_handoff(player, truck, 2., door, door));
        assert!(!home_handoff(player, truck, 0., door, player));
        assert!(!home_handoff(player, door, 0., door, door));
        for bad in [[-1050., -1049., 12.], [0.; 3], [f32::NAN; 3], player] {
            assert!(!home_handoff(player, truck, 0., bad, bad));
        }
    }
    #[test]
    fn pickup_excludes_overpasses_and_bad_positions() {
        assert!(pickup_ok([0., 0., 0.], [10., 2., 2.]));
        assert!(!pickup_ok([0., 0., 0.], [0., 0., 20.]));
        assert!(!pickup_ok([0., 0., 0.], [f32::NAN, 0., 0.]));
        assert!(!pickup_ok([0., 0., 0.], [50., 0., 0.]));
    }
    #[test]
    fn medical_priority_preserves_obstacle_stops_and_ordinary_ride_style() {
        assert_eq!(driving_style(false, false), 786603);
        assert_eq!(driving_style(false, true), 0x0010_4083);
        for retry in [true, false] {
            assert_eq!(driving_style(true, retry) & 3, 3);
            assert_eq!(driving_style(true, retry) ^ driving_style(false, retry), 0x80);
        }
    }
    #[test]
    fn emergency_curb_search_skips_overpasses_and_looks_past_the_car_park() {
        let from = [0., 0., 3.];
        let overpass = [1., 1., 13.];
        let road = [33., 0., 2.];
        assert_eq!(rescue_curb(from, Some(overpass), |q| (q[0] > 24.).then_some(road)), Some(road));
        assert_eq!(rescue_curb(from, Some(road), |_| Some([7., 0., 2.])), Some([7., 0., 2.]));
        assert_eq!(rescue_curb(from, Some(overpass), |_| Some([55., 0., 2.])), None);
        assert!(!pickup_ok(from, road));
    }

    #[test]
    fn assisted_carry_rejects_closed_walls_and_requires_both_legs() {
        let from = [0., 0., 2.];
        let to = [28., 0., 2.];
        assert!(open_access(from, to, |a, b| a[1] > 0. || b[1] > 0.));
        assert!(!open_access(from, to, |_, b| b[1] != 0.));
        assert!(!open_access(from, to, |a, _| a[1] != 0.));
        assert!(!open_access(from, [28., 0., 7.], |_, _| true));
        assert!(!open_access(from, [65., 0., 2.], |_, _| true));
    }

    #[test]
    fn armored_offset_lane_brakes_before_passing_the_curb() {
        // 093852-779, interpolating between the two logged approach samples.
        let player = [-1068.10, -1015.60, 2.89];
        let curb = [-1080.03, -1015.24, 1.72];
        let lane = [-1086.98, -1008.24, 2.40];
        let stopped = [-1088.25, -1013.08, 2.40];
        assert!(dist(stopped, curb) > 7.);
        assert!(!offset_brake([-1084.82, -1000.01, 2.40], curb, 2.885));
        assert!(offset_brake(lane, curb, 2.885));
        assert!(!offset_brake(lane, curb, 2.885 - std::f32::consts::PI));
        assert!(offset_access(player, stopped, curb, |_, _| true));
        assert!(open_access(player, stopped, |_, _| true));
        assert!(!offset_access(player, stopped, curb, |_, _| false));
        assert!(!offset_access(player, [-1088., -1013., 6.], curb, |_, _| true));
        assert!(!offset_access(player, [-1096., -1013., 2.], curb, |_, _| true));
    }

    #[test]
    fn inbound_truck_can_brake_at_a_clear_gap_before_turning_level() {
        // 124831-703. The curb is measured. Approximate the inbound lane
        // from the spawn and the w36 driver census (-1088.10, -1010.01).
        let curb = [-1080.03, -1015.24, 1.72];
        let previous = [-1085., -1003., 2.4];
        let car = [-1086., -1005., 2.4];
        assert!(!offset_brake(car, curb, 0.));
        assert!(inbound_offset(previous, car, curb));
        assert!(!inbound_offset(car, previous, curb));
        assert!(!inbound_offset(car, car, curb));
        assert!(!inbound_offset(previous, car, [-1091., -1015., 2.]));
        assert!(!inbound_offset(previous, car, [-1080., -1021., 2.]));
        // Even an inbound truck must have room for the whole 5 m roll.
        assert!(!inbound_offset([14.8, -1., 2.], [14.8, 0., 2.], [0., 0., 2.]));
    }

    #[test]
    fn offset_stretcher_checks_both_legs_all_the_way_to_the_unit() {
        let patient = [0., 0., 2.];
        let curb = [12., 0., 2.];
        let car = [22., 0., 2.4];
        let route = |car, clear: fn(Pos, Pos) -> bool| {
            stop_access(patient, car, curb, curb, |_| unreachable!(), clear)
        };
        assert!(route(car, |a, b| a[1] > 0. || b[1] > 0.));
        assert!(!route(car, |a, _| a[1] > 0.));
        assert!(!route(car, |_, b| b[1] > 0.));
        // A wall in the last two metres blocks every approach.
        assert!(!route(car, |_, b| b[0] < 20.));
        assert!(!route([12., 0., 2.], |a, b| a[1] > 0. || b[1] > 0.));
        assert!(!route([22., 0., 5.], |_, _| true));
        assert!(!route([27.1, 0., 2.], |_, _| true));
    }

    #[test]
    fn armored_receding_lane_uses_measured_motion_only_near_dispatch() {
        // 121817-872: the first HUD reading was 16 m. The initial node
        // here is an estimate; the 2.98 s and 4.98 s samples are measured.
        let booked = [-1080.03, -1015.24, 1.72];
        let start = [-1074.65, -1000.22, 1.72];
        let first = [-1074.20, -998.75, 2.43];
        let later = [-1072.14, -994.91, 2.44];
        let player = [-1068.10, -1015.61, 2.89];
        assert!(!to_site(first, booked));
        assert!(leaving_curb(start, first, booked, start, 2028, 2.2));
        assert!(stop_access(player, first, booked, start, Some, |_, _| true));
        assert!(stop_access(player, later, booked, start, Some, |_, _| true));
        assert!(!leaving_curb(first, first, booked, start, 2028, 2.2));
        assert!(!leaving_curb(later, first, booked, start, 2028, 2.2));
        assert!(!leaving_curb(start, first, booked, start, 5100, 2.2));
        assert!(!leaving_curb(start, first, booked, start, 2028, 10.));
        assert!(!leaving_curb(start, later, booked, start, 4023, 2.2));
        // 093852-779 was inbound and must continue to its normal offset stop.
        let inbound = [-1084.82, -1000.01, 2.40];
        let north = [-1084., -996.5, 1.72];
        assert!(!leaving_curb(north, inbound, booked, north, 2034, 4.8));
    }

    #[test]
    fn approach_curb_requires_the_same_road_and_two_open_sightlines() {
        let player = [0., 0., 3.];
        let booked = [12., 0., 2.];
        let curb = [12., 16., 2.];
        let car = [12., 17., 2.6];
        assert!(!stop_access(player, car, booked, curb, |_| None, |_, _| true));
        for wrong in [[12., 16., 9.], [8., 16., 2.], [f32::NAN, 16., 2.]] {
            assert!(!stop_access(player, car, booked, curb, |_| Some(wrong), |_, _| true));
        }
        for blocked in [16., 17.] {
            assert!(!stop_access(player, car, booked, curb, Some, |_, b| b[1] != blocked));
        }
        assert!(!stop_access(player, [12., 17., 7.], booked, curb, Some, |_, _| true));
        assert!(!stop_access(player, [12., 0.9, 2.6], booked, curb, Some, |_, _| true));
        assert!(!stop_access(player, car, [28., 0., 2.], curb, Some, |_, _| true));
        assert!(stop_access(player, car, curb, curb, |_| unreachable!(), |_, _| true));
    }

    #[test]
    fn armored_pickup_is_local_and_waits_for_the_crew() {
        let site = [1., 5., 2.];
        let player = [12., 5., 2.];
        assert!(to_site(site, [16., 5., 2.]));
        assert!(!to_site(site, [16.1, 5., 2.]));
        assert!(!to_site(site, [1., 5., 8.]));
        assert!(!to_site([f32::NAN, 0., 0.], site));
        assert!(!can_evac(None, 5000, player, site, 0.0));
        assert!(!can_evac(Some(2000), 3499, player, site, 0.0));
        assert!(can_evac(Some(2000), 3500, player, site, 0.3));
        assert!(!can_evac(Some(2000), 3500, player, site, 1.0));
        assert!(!can_evac(Some(2000), 3500, [1., 5., 8.], site, 0.0));
        assert!(!can_evac(Some(2000), 3500, [14., 5., 2.], site, 0.0));
    }
    #[test]
    fn transport_rows_match_services() {
        for entry in rows() {
            assert!(is_ours(entry.key));
            assert!(detail(entry.key).is_some());
        }
        assert!(!is_ours(0x5254_0003));
    }
}
