//! PandaMed Platinum. One live injury per dispatch. Only the maker thread
//! samples health, creates personnel or touches entities. Rides own the
//! actual vehicles, seats, boarding and verified arrival at the home.
use super::{
    CREATE_PED, DOES_ENTITY_EXIST, ENTITY_HANDLE, FREEZE_ENTITY_POSITION, GET_ENTITY_COORDS,
    GET_ENTITY_HEALTH, GET_ENTITY_MODEL, GET_INTERIOR_FROM_ENTITY, PED_POOL,
    SET_ENTITY_AS_MISSION_ENTITY, SET_ENTITY_COORDS_NO_OFFSET, TASK_PIN, TASK_UNPIN, THREAD_ID,
    air, call, dist, guards, lottest, mm3, place, rides, staff, unplace,
};
use crate::modaddr::Addr;
use larp_hle::settings::shop as menu;
use std::sync::Mutex;

type Pos = [f32; 3];
type Ped = [u64; 2];
const NONE: Ped = [0; 2];
const MAX_HEALTH: Addr = Addr(0x3c0_a3e0);
const HEAL: Addr = Addr(0x3c1_3be0);
const DEAD: Addr = Addr(0x4bd_0030);
const IN_ANY: Addr = Addr(0x4bf_5e90);
const CUTSCENE: Addr = Addr(0x4bf_56c0);
const SWITCHING: Addr = Addr(0x445_fe00);
const REQUEST: Addr = Addr(0x446_1060);
const READY: Addr = Addr(0x446_95e0);
const RELEASE: Addr = Addr(0x446_0770);
const MEDIC: &str = "s_m_x_aa_emt_00";
const BACKUP: &str = "s_m_x_aa_privatesecurityhighend_00";
const RESPONSE_MS: u64 = 30_000;
const REARM_MS: u64 = 90_000;

#[derive(Clone, Copy)]
struct Site {
    roof: Pos,
    ground: Pos,
    heading: f32,
    start: u64,
    airborne: bool,
}
impl Site {
    // Stagger the two pairs on opposite sides of the fuselage. Keep
    // the touchdown centre open even if all four stay at their posts.
    fn position(self, index: usize, progress: f32) -> Pos {
        let t = progress.clamp(0., 1.);
        let (sin, cos) = self.heading.sin_cos();
        let side = if index % 2 == 0 { -1. } else { 1. };
        let r = side * if self.airborne { 2.1 + 2.4 * t } else { 3.8 };
        let f = if index < 2 { 1.0 } else { -1.1 };
        [
            self.ground[0] + r * cos - f * sin,
            self.ground[1] + r * sin + f * cos,
            self.roof[2] + (self.ground[2] + 1. - self.roof[2]) * t,
        ]
    }
}

struct Task {
    ptr: usize,
    holder: [u64; 4],
    owner: u32,
    began: u64,
    index: usize,
}
#[derive(Default, Clone, Copy)]
struct Medic {
    ped: Ped,
    descent: Option<(Site, u64)>,
}
#[derive(Default)]
struct State {
    generation: u64,
    player: Ped,
    previous: Option<i32>,
    cooldown: u64,
    active: Option<Incident>,
}
struct Incident {
    since: u64,
    to: Pos,
    order: Option<bool>,
    air: bool,
    boarded: bool,
    boarded_at: Option<u64>,
    finishing: bool,
    site: Option<Site>,
    next: usize,
    task: Option<Task>,
    team: [Medic; 4],
    requested: [u64; 2],
    model: u64,
    scan_at: u64,
}
impl Incident {
    fn new(now: u64, to: Pos, air: bool) -> Self {
        Self {
            since: now,
            to,
            order: Some(air),
            air,
            boarded: false,
            boarded_at: None,
            finishing: false,
            site: None,
            next: 0,
            task: None,
            team: [Medic::default(); 4],
            requested: [0; 2],
            model: 0,
            scan_at: 0,
        }
    }
    fn vehicle_ended(&mut self, now: u64) {
        // Never dispatch another vehicle if a passenger gets out or the
        // trip completes. Only an unsuccessful pickup gets a fallback.
        if self.air
            && !self.boarded
            && !self.finishing
            && now.saturating_sub(self.since) < RESPONSE_MS
        {
            self.air = false;
            self.order = Some(false);
            self.site = None;
            menu::status("PandaMed   Landing unavailable. Armored unit en route.");
        } else {
            self.finishing = true;
        }
    }
}
static STATE: Mutex<State> = Mutex::new(State {
    generation: 0,
    player: NONE,
    previous: None,
    cooldown: 0,
    active: None,
});

pub(super) fn is_medic(ped: Ped) -> bool {
    staff::protected_by(&STATE, |s| {
        s.active
            .as_ref()
            .is_some_and(|i| i.team.iter().any(|p| p.ped == ped))
    })
}

fn incident<T>(update: impl FnOnce(&mut Incident) -> T) -> Option<T> {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if s.generation != crate::modsave::generation() {
        return None;
    }
    s.active.as_mut().filter(|r| !r.finishing).map(update)
}

pub(super) fn order() -> Option<(bool, Pos)> {
    incident(|i| i.order.take().map(|air| (air, i.to))).flatten()
}
pub(super) fn cancel() {
    incident(|i| i.finishing = true);
}

pub(super) unsafe fn interrupts(image: usize) -> bool {
    unsafe {
        image + CUTSCENE == 0
            || image + SWITCHING == 0
            || call(image + CUTSCENE, &[])[0] & 255 != 0
            || call(image + SWITCHING, &[])[0] & 255 != 0
    }
}

pub(super) fn awaiting_road() -> bool {
    incident(|i| !i.air && !i.boarded).unwrap_or(false)
}
pub(super) fn awaiting_air() -> bool {
    incident(|i| i.air && !i.boarded).unwrap_or(false)
}
pub(super) fn onboard() {
    incident(|i| {
        if !i.boarded {
            tracing::info!("PandaMed: passenger confirmed, air {}", i.air);
        }
        i.boarded = true;
    });
}

pub(super) fn road_site(pos: Pos, heading: f32) {
    incident(|i| {
        if !i.air && i.site.is_none() {
            i.site = Some(Site {
                roof: pos,
                ground: [pos[0], pos[1], pos[2] - 0.6],
                heading,
                start: i.since,
                airborne: false,
            });
        }
    });
}

/// Hold the aircraft briefly above the verified landing area while the
/// detail descends. Never keep the player waiting on a failed spawn.
pub(super) fn deploy(pos: Pos, ground: Pos, heading: f32, now: u64) -> bool {
    incident(|i| {
        if !i.air || i.boarded {
            return false;
        }
        let site = i.site.get_or_insert(Site {
            roof: pos,
            ground,
            heading,
            start: now,
            airborne: true,
        });
        now.saturating_sub(site.start) < 2200
            && (i.next < i.team.len()
                || i.task.is_some()
                || i.team.iter().any(|p| p.descent.is_some()))
    })
    .unwrap_or(false)
}

fn critical(then: Option<i32>, health: i32, max: i32) -> bool {
    (1..=10000).contains(&max)
        && (1..=max).contains(&health)
        && health * 100 <= max * 35
        && then.is_some_and(|v| v > health)
}

unsafe fn ours(image: usize, ped: Ped, model: u64) -> bool {
    unsafe {
        ped != NONE
            && model != 0
            && call(image + DOES_ENTITY_EXIST, &ped)[0] & 255 != 0
            && call(image + GET_ENTITY_MODEL, &ped)[0] == model
    }
}

/// A pending create must always be polled on its owner, including during
/// teardown. A new script thread cannot safely touch an old task pointer.
unsafe fn units(image: usize, native: usize, me: Ped, pos: Pos, now: u64, i: &mut Incident) {
    unsafe {
        let thread = call(image + THREAD_ID, &[])[0] as u32;
        if let Some(t) = &mut i.task {
            if t.owner != thread {
                i.task = None;
                i.finishing = true;
            } else if let Some((ped, _)) = lottest::poll(image, t.ptr, &mut t.holder, t.began, now)
            {
                let idx = t.index;
                i.task = None;
                if ours(image, ped, i.model) {
                    call(
                        image + SET_ENTITY_AS_MISSION_ENTITY,
                        &[ped[0], ped[1], 1, 1],
                    );
                    guards::equip_medic(image, ped);
                    let descent = i
                        .site
                        .filter(|s| s.airborne && now.saturating_sub(s.start) < 1550)
                        .map(|s| (s, now));
                    if descent.is_some() {
                        call(image + FREEZE_ENTITY_POSITION, &[ped[0], ped[1], 1]);
                    }
                    i.team[idx] = Medic { ped, descent };
                    tracing::info!(
                        "PandaMed: medic {} deployed, air {}",
                        idx + 1,
                        descent.is_some()
                    );
                }
            } else if now.saturating_sub(t.began) > 31_000 {
                // poll handles ordinary timeouts at 30s. An unreadable
                // task must not retain the incident and model forever.
                tracing::warn!("PandaMed: medic task unavailable");
                i.task = None;
                i.finishing = true;
            }
        }
        // Prefer the title's EMT uniform. Stream the proven fallback in
        // parallel so a slow costume cannot stall a short hover. Once the
        // first unit is dispatched, keep its exact model for handle checks.
        if i.site.is_some() && !i.finishing && !i.boarded && i.model == 0 {
            for model in i.requested {
                if model != 0 && call(image + READY, &[model])[0] & 255 != 0 {
                    i.model = model;
                    tracing::info!("PandaMed: response team model {model:016x}");
                    break;
                }
            }
        }
        if let Some(site) = i.site
            && !i.finishing
            && !i.boarded
            && i.next < i.team.len()
            && i.task.is_none()
            && (!site.airborne || now.saturating_sub(site.start) < 1150)
            && super::spawn_allowed(image)
            && i.model != 0
        {
            let index = i.next;
            i.next += 1;
            let at = site.position(index, if site.airborne { 0. } else { 1. });
            if let Some((ptr, holder)) =
                air::start_driver(image, native, i.model, at, site.heading.to_degrees())
            {
                i.task = Some(Task {
                    ptr,
                    holder,
                    began: now,
                    index,
                    owner: thread,
                });
            }
        }
        let scan = now >= i.scan_at && !i.boarded && !i.finishing;
        let targets = if scan && i.team.iter().any(|p| p.ped != NONE) {
            i.scan_at = now + 300;
            guards::attackers(image, me, pos, &i.team.map(|p| p.ped))
        } else {
            Vec::new()
        };
        for (idx, m) in i.team.iter_mut().enumerate() {
            let [a, b] = m.ped;
            if !ours(image, m.ped, i.model) {
                *m = Medic::default();
                continue;
            }
            if let Some((site, start)) = m.descent {
                let t = now.saturating_sub(start) as f32 / 880.;
                let end = t >= 1. || i.finishing || !i.air;
                let q = place(site.position(idx, if end { 1. } else { t }));
                call(
                    image + SET_ENTITY_COORDS_NO_OFFSET,
                    &[a, b, q[0], q[1], 0, 0, 0, 0],
                );
                if !end {
                    continue;
                }
                call(image + FREEZE_ENTITY_POSITION, &[a, b, 0]);
                m.descent = None;
            }
            if i.finishing {
                guards::remove_medic(image, m.ped);
                *m = Medic::default();
            } else if !targets.is_empty() {
                guards::cover(image, m.ped, targets[idx % targets.len()]);
            }
        }
    }
}

/// Offline regression only. Fire once on the disposable test profile.
fn drill_due() -> bool {
    use std::sync::{
        LazyLock,
        atomic::{AtomicBool, Ordering},
    };
    static AT: LazyLock<Option<u64>> = LazyLock::new(|| {
        if std::env::var("LARP_TEST_DND").as_deref() != Ok("1") {
            return None;
        }
        let start = std::env::var("LARP_MED_TEST_AT")
            .ok()?
            .parse::<u64>()
            .ok()?;
        (15..=240).contains(&start).then_some(start * 1000)
    });
    static DONE: AtomicBool = AtomicBool::new(false);
    AT.is_some_and(|start| menu::world_ms().is_some_and(|t| (start..start + 5000).contains(&t)))
        && !DONE.swap(true, Ordering::AcqRel)
}

/// Once per maker tick, before rides consume this frame's order.
pub(super) unsafe fn tick(image: usize, native: usize, me: Ped, now: u64) {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let generation = crate::modsave::generation();
    if s.generation != generation {
        *s = State {
            generation,
            ..State::default()
        };
    }
    if s.active.is_none() && !crate::shop::med::owned() {
        return;
    }
    if !crate::modsave::ready() || crate::shopclock::standing() || me == NONE {
        return;
    }
    unsafe {
        if [
            GET_ENTITY_HEALTH,
            MAX_HEALTH,
            HEAL,
            DEAD,
            IN_ANY,
            CUTSCENE,
            SWITCHING,
            REQUEST,
            READY,
            RELEASE,
            THREAD_ID,
            CREATE_PED,
            SET_ENTITY_AS_MISSION_ENTITY,
            SET_ENTITY_COORDS_NO_OFFSET,
            FREEZE_ENTITY_POSITION,
            TASK_PIN,
            TASK_UNPIN,
            GET_ENTITY_COORDS,
            DOES_ENTITY_EXIST,
            GET_ENTITY_MODEL,
            super::IS_MODEL_IN_CDIMAGE,
            guards::IS_MODEL_A_PED,
            GET_INTERIOR_FROM_ENTITY,
            PED_POOL,
            ENTITY_HANDLE,
        ]
        .iter()
        .any(|a| image + *a == 0)
        {
            return;
        }
        if interrupts(image) {
            s.previous = None;
            return;
        }
        let mut health = call(image + GET_ENTITY_HEALTH, &me)[0] as i32;
        if s.active.is_none() && s.previous.is_some() && s.player == me && health > 0 && drill_due()
        {
            let max = call(image + MAX_HEALTH, &[me[0], me[1], 0])[0] as i32;
            if (10..=10000).contains(&max)
                && health > max / 3
                && !rides::busy()
                && crate::shop::med::destination().is_some()
            {
                call(image + HEAL, &[me[0], me[1], (max / 3) as u64, 0, 0, 0, 0]);
                health = call(image + GET_ENTITY_HEALTH, &me)[0] as i32;
                tracing::info!("PandaMed drill: patient now {health}/{max}");
            }
        }
        let dead = health <= 0 || call(image + DEAD, &[me[0], me[1], 1])[0] & 255 != 0;
        let changed = s.player != me;
        s.player = me;
        let before = if changed || dead {
            s.previous = None;
            None
        } else {
            s.previous.replace(health)
        };
        if s.active.is_none() && (dead || now < s.cooldown || !before.is_some_and(|v| v > health)) {
            return;
        }
        let max = call(image + MAX_HEALTH, &[me[0], me[1], 0])[0] as i32;
        let pos = unplace(&call(image + GET_ENTITY_COORDS, &[me[0], me[1], 1]));
        if s.active.is_none() {
            if !critical(before, health, max)
                || rides::busy()
                || !super::spawn_allowed(image)
                || call(image + IN_ANY, &[me[0], me[1], 0, 0, 0])[0] & 255 != 0
            {
                return;
            }
            let Some((_, name, [x, y, z, _])) = crate::shop::med::destination() else {
                return;
            };
            let to = [x, y, z];
            let air =
                call(image + GET_INTERIOR_FROM_ENTITY, &me)[0] as u32 == 0 && dist(pos, to) >= 100.;
            let mut response = Incident::new(now, to, air);
            for (slot, name) in response.requested.iter_mut().zip([MEDIC, BACKUP]) {
                let model = mm3(name);
                if call(image + super::IS_MODEL_IN_CDIMAGE, &[model])[0] & 255 != 0
                    && call(image + guards::IS_MODEL_A_PED, &[model])[0] & 255 != 0
                {
                    call(image + REQUEST, &[model]);
                    *slot = model;
                }
            }
            s.active = Some(response);
            s.cooldown = now + REARM_MS;
            tracing::info!("PandaMed: critical {health}/{max}, extracting to {name}, air {air}");
        }
        let i = s.active.as_mut().unwrap();
        let elapsed = now.saturating_sub(i.since);
        i.finishing |= changed || dead || !crate::shop::med::owned();
        if !i.finishing && i.order.is_none() && !rides::busy() {
            i.vehicle_ended(now);
        }
        // Stabilize only a living patient while extraction is underway,
        // never revive the dead or change the player's invulnerability.
        if !i.finishing && elapsed < RESPONSE_MS && (1..=10000).contains(&max) {
            let floor = if i.boarded || i.team.iter().any(|m| m.ped != NONE && m.descent.is_none())
            {
                max
            } else {
                max * 2 / 3
            };
            if health < floor {
                call(image + HEAL, &[me[0], me[1], floor as u64, 0, 0, 0, 0]);
            }
        }
        // Leave the team covering the departure, instead of popping out
        // of view on the same frame as emergency boarding.
        if i.boarded && now.saturating_sub(*i.boarded_at.get_or_insert(now)) >= 8000
            || (!i.boarded && elapsed > RESPONSE_MS)
        {
            i.finishing = true;
        }
        units(image, native, me, pos, now, i);
        if i.finishing && i.task.is_none() {
            for model in i.requested {
                if model != 0 {
                    call(image + RELEASE, &[model]);
                }
            }
            tracing::info!(
                "PandaMed: response ended after {elapsed} ms, boarded {}",
                i.boarded
            );
            s.active = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn team_uses_indexed_emt_and_a_distinct_backup() {
        assert_eq!(mm3(MEDIC), 0x9039_78ed_51a7_b94a);
        assert_eq!(mm3(BACKUP), 0x338c_29cb_996d_7d58);
    }
    #[test]
    fn critical_requires_fresh_damage_to_a_living_patient() {
        assert!(critical(Some(92), 62, 178));
        for (a, b, m) in [
            (92, 63, 178),
            (62, 62, 178),
            (50, 60, 178),
            (67, 0, 178),
            (60, 30, 0),
        ] {
            assert!(!critical(Some(a), b, m));
        }
        assert!(!critical(None, 60, 178));
    }
    #[test]
    fn blocked_air_tries_road_once_and_never_after_boarding() {
        let mut i = Incident::new(0, [22., 33., 4.], true);
        i.order.take();
        i.vehicle_ended(500);
        assert_eq!(i.order.take(), Some(false));
        i.vehicle_ended(1300);
        assert!(i.finishing && i.order.is_none());
        let mut i = Incident::new(0, [22., 33., 4.], true);
        i.boarded = true;
        i.order.take();
        i.vehicle_ended(2000);
        assert!(i.finishing && i.order.is_none());
    }
    #[test]
    fn armored_team_stays_on_flanks_in_every_direction() {
        for octant in 0..8 {
            let heading = octant as f32 * std::f32::consts::FRAC_PI_4;
            let (sin, cos) = heading.sin_cos();
            let site = Site {
                roof: [7., 12., 2.6],
                ground: [7., 12., 2.],
                heading,
                start: 0,
                airborne: false,
            };
            for n in 0..4 {
                let [x, y, z] = site.position(n, 1.);
                let lateral = (x - 7.) * cos + (y - 12.) * sin;
                assert!((lateral.abs() - 3.8).abs() < 0.001);
                assert_eq!(lateral.is_sign_positive(), n % 2 == 1);
                assert_eq!(z, 3.);
            }
        }
    }
    #[test]
    fn medics_descend_from_rotated_aircraft_and_leave_the_pad_open() {
        let s = Site {
            roof: [0., 0., 9.],
            ground: [0.; 3],
            heading: 1.0,
            start: 0,
            airborne: true,
        };
        for n in 0..4 {
            let end = s.position(n, 1.);
            assert_eq!(end[2], 1.);
            assert!(dist(end, [0., 0., 1.]) > 4.);
            assert!(s.position(n, 0.)[2] > s.position(n, 0.5)[2]);
            for other in 0..n {
                assert!(dist(end, s.position(other, 1.)) > 1.9);
            }
        }
    }
}
