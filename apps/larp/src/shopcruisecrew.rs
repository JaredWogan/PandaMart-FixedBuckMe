//! People on the moving ship. The maker owns creation and deletion. The
//! rig only carries the current roster, in the same local frame as the deck.

use super::super::{GET_ENTITY_MODEL, IS_MODEL_IN_CDIMAGE, Maker, guards, staff, stretch};
use super::{
    BLOCK_EVENTS, DELETE_PED, DOES_EXIST, FREEZE, INVINCIBLE, IS_A_PLAYER, KEEP_TASK,
    SET_COORDS_NO_OFFSET, SET_ENTITY_AS_MISSION_ENTITY, SET_HEADING, TASK_UNPIN,
    call, deck, f, joaat, mm3, party, place, read, security, u64_at,
};
use std::sync::Mutex;
use crate::modaddr::Addr;

const CREATE_ATTACHED: Addr = Addr(0x445_d0d0);
const DELETE_POINT: Addr = Addr(0x445_d230);
const USE_POINT: Addr = Addr(0x44c_8b70);
const POINT_COORDS: Addr = Addr(0x446_1e80);
const POINT_ENTITY: Addr = Addr(0x445_f020);
const POINT_EXISTS: Addr = Addr(0x446_1ef0);

unsafe fn exists(image: usize, point: Handle) -> bool {
    point != [0; 2] && unsafe { call(image + POINT_EXISTS, &point)[0] } & 255 != 0
}

unsafe fn forget(image: usize, mut point: Handle) {
    if unsafe { exists(image, point) } {
        unsafe { call(image + DELETE_POINT, &[point.as_mut_ptr() as u64]) };
    }
}

type Handle = [u64; 2];

// A fully furnished promenade leaves 13 slots above the game reserve on
// the test ship. Always ask through staff::ask's live capacity check too.
pub(super) const LIMIT: usize = 10;
const ROOT: f32 = 1.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Security,
    Party,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Post {
    role: Role,
    index: usize,
}

impl Post {
    fn at(self) -> [f32; 4] {
        match self.role {
            Role::Security => security::POSTS[self.index],
            Role::Party => party::POSTS[self.index],
        }
    }

    fn scenario(self, variation: usize) -> u32 {
        match self.role {
            Role::Security => guards::WAIT_POSE,
            Role::Party => joaat(party::SCENARIOS[(self.index + variation) % party::SCENARIOS.len()]),
        }
    }

    fn models(self) -> &'static [&'static str] {
        match self.role {
            Role::Security => security::MODELS,
            Role::Party => party::MODELS,
        }
    }

    unsafe fn model(self, image: usize, variation: usize) -> Option<u64> {
        let models = self.models();
        (0..models.len()).map(|n| mm3(models[(self.index + variation + n) % models.len()]))
            .find(|&m| unsafe {
                call(image + IS_MODEL_IN_CDIMAGE, &[m])[0] & 255 != 0
                    && call(image + guards::IS_MODEL_A_PED, &[m])[0] & 255 != 0
            })
    }
}

// Favour incumbents at the streaming boundary. Give both packs a fair
// share, even if one has many more posts near the passenger than the other.
fn nearby(local: [f32; 3], enabled: [bool; 2], present: impl Fn(Post) -> bool) -> Vec<Post> {
    let mut wanted = Vec::with_capacity(LIMIT);
    for (role, posts) in [(Role::Security, security::POSTS), (Role::Party, party::POSTS)] {
        if !enabled[role as usize] { continue; }
        let mut ranked = Vec::new();
        for (index, &[x, y, z, _]) in posts.iter().enumerate() {
            let post = Post { role, index };
            let live = present(post);
            let dz = (local[2] - z).abs();
            let distance = (local[0] - x).hypot(local[1] - y);
            if dz > 7. || (!live && distance.hypot(dz) < 2.) { continue; }
            let score = distance.hypot(3. * dz) - if live { 8. } else { 0. };
            if score < 85. { ranked.push((post, score)); }
        }
        ranked.sort_by(|a, b| a.1.total_cmp(&b.1));
        let slots = if enabled == [true, true] { LIMIT / 2 } else { LIMIT };
        wanted.extend(ranked.into_iter().take(slots).map(|(post, _)| post));
    }
    wanted
}

struct Request {
    post: Post,
    model: u64,
    task: usize,
    holder: [u64; 4],
    since: u64,
}

// Leaving the ship does not cancel the game's asynchronous request. Poll
// this last one on the maker even when the ship itself no longer exists.
static RETIRED: Mutex<Option<Request>> = Mutex::new(None);

impl Request {
    // Take the complete request out of its slot before unpinning. An
    // unreadable task also times out, so it cannot hold the queue open.
    unsafe fn poll(slot: &mut Option<Self>, image: usize, now: u64) -> Option<(Post, u64, Handle)> {
        let pending = slot.as_ref()?;
        let bytes = read(pending.task, 0x40);
        let status = bytes.as_ref().map_or(0, |b| b[0x12]);
        if !matches!(status, 5..=7) && now.saturating_sub(pending.since) < 30_000 {
            return None;
        }
        let mut done = slot.take()?;
        // Never treat the result field of a timed-out, unfinished task as
        // an entity handle.
        let entity = bytes.filter(|_| matches!(status, 5..=7))
            .map_or([0; 2], |b| [u64_at(&b, 0x28), u64_at(&b, 0x30)]);
        // SAFETY: staff::ask checked both entry points and pinned this task.
        unsafe {
            let unpin: extern "C" fn(*mut u64) = std::mem::transmute(image + TASK_UNPIN);
            unpin(done.holder.as_mut_ptr());
        }
        Some((done.post, done.model, entity))
    }
}

pub(super) unsafe fn live(image: usize, entity: Handle, model: u64) -> bool {
    unsafe {
        entity != [0; 2] && call(image + DOES_EXIST, &entity)[0] & 255 != 0
            && call(image + GET_ENTITY_MODEL, &entity)[0] == model
            && call(image + IS_A_PLAYER, &entity)[0] & 255 == 0
    }
}

unsafe fn remove(image: usize, mut entity: Handle, model: u64) {
    unsafe {
        if !live(image, entity, model) { return; }
        call(image + SET_ENTITY_AS_MISSION_ENTITY, &[entity[0], entity[1], 1, 1]);
        call(image + FREEZE, &[entity[0], entity[1], 0]);
        call(image + DELETE_PED, &[entity.as_mut_ptr() as u64]);
    }
}

/// # Safety
/// On the maker thread, including when the player has already gone ashore.
pub(super) unsafe fn retire_finished(image: usize, now: u64) {
    let mut retired = RETIRED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, model, entity)) = unsafe { Request::poll(&mut retired, image, now) } {
        drop(retired);
        unsafe { remove(image, entity, model) };
    }
}

struct Member {
    post: Post,
    entity: Handle,
    model: u64,
    thread: u32,
    check_at: u64,
    variation: usize,
    point: Handle,
    paused: bool,
}

impl Member {
    fn mount(&self) -> stretch::RoomMount {
        let [x, y, z, turn] = self.post.at();
        stretch::RoomMount { entity: self.entity, model: self.model, loc: [x, y, z + ROOT], turn }
    }

    // In-place scenarios pull the actor back to a fixed world position.
    // Attach the activity to the level plate, not to the walking surface
    // which can move independently of the ship during a lift ride.
    unsafe fn moving_point(&self, image: usize, plate: Handle, origin: [f32; 3], h: f32) -> Handle {
        if [CREATE_ATTACHED, DELETE_POINT, USE_POINT, POINT_COORDS, POINT_ENTITY, POINT_EXISTS]
            .iter().any(|&key| image + key == 0) { return [0; 2]; }
        let [fw, rt, z, yaw] = self.post.at();
        let q = place([rt, fw, z - super::plate_z()]);
        let kind = u64::from(self.post.scenario(self.variation));
        let expected = deck::world(origin, h, [fw, rt], z);
        unsafe {
            let ret = call(image + CREATE_ATTACHED,
                &[plate[0], plate[1], 0, 0, kind, q[0], q[1], f(yaw.to_radians()), 0, 0, 0]);
            let point = [ret[0], ret[1]];
            if !exists(image, point) {
                tracing::info!("cruise post point: unavailable {:?}", self.post);
                return [0; 2];
            }
            let at = super::super::unplace(&call(image + POINT_COORDS, &[point[0], point[1], 0]));
            let alt = super::super::unplace(&call(image + POINT_COORDS, &[point[0], point[1], 1]));
            let owner = call(image + POINT_ENTITY, &point);
            let linked = owner[..2] == plate;
            let close = [at,alt].iter().any(|p| (p[0]-expected[0]).hypot(p[1]-expected[1]).hypot(p[2]-z) < 0.75);
            tracing::info!("cruise post point: {:?} linked {linked} near {close} at {at:.2?} alt {alt:.2?} expected {expected:.2?}", self.post);
            if close && linked { return point; }
            forget(image, point);
        }
        [0; 2]
    }

    unsafe fn start_idle(&self, image: usize) {
        if self.paused { return; }
        let [a, b] = self.entity;
        if self.point != [0; 2] {
            if unsafe { exists(image, self.point) } {
                let [p,q] = self.point;
                // Seamless entry at the existing deck post. No walk-up task.
                let dance = self.post.role == Role::Party;
                unsafe { call(image + USE_POINT, &[a,b,p,q,0,u64::from(u32::MAX),
                    u64::from(!dance),u64::from(dance),0,0,f(-1.),0,0]) };
            }
            return;
        }
        let scenario = self.post.scenario(self.variation);
        unsafe { call(image + staff::SCENARIO_IN_PLACE, &[a, b, u64::from(scenario), 0, 1, 0, f(-1.), 0]) };
    }

    unsafe fn arrive(&self, image: usize, origin: [f32; 3], h: f32) {
        let [a, b] = self.entity;
        let [x, y, z, turn] = self.post.at();
        // The ship can have moved substantially while the model streamed.
        // Place the root once, then leave animation and carriage to the rig.
        let q = place(deck::world(origin, h, [x, y], z + ROOT));
        unsafe {
            call(image + SET_ENTITY_AS_MISSION_ENTITY, &[a, b, 1, 1]);
            call(image + BLOCK_EVENTS, &[a, b, 1]);
            call(image + KEEP_TASK, &[a, b, 1]);
            call(image + INVINCIBLE, &[a, b, 1]);
            call(image + FREEZE, &[a, b, 1]);
            call(image + SET_COORDS_NO_OFFSET, &[a, b, q[0], q[1], 1, 1, 0, 0]);
            call(image + SET_HEADING, &[a, b, f(h + turn.to_radians())]);
            if self.post.role == Role::Security {
                guards::posted_security(image, self.entity);
            }
            self.start_idle(image);
        }
    }
}

// Only the performers have a continuous activity on the moving ship.
// If their local point went away, let the deck carry them until we stop.
// Never start a world-space approach while the deck is in motion.
fn pause_post(sailing: bool, role: Role, has_point: bool) -> bool {
    sailing && (role != Role::Party || !has_point)
}

pub(super) struct Crew {
    boat: Handle,
    sailing: bool,
    members: Vec<Member>,
    pending: Option<Request>,
    next: u64,
    report: u64,
    retry: [u64; 2],
    variation: [usize; 2],
}

impl Crew {
    pub(super) fn contains(&self, ped: Handle) -> bool {
        self.members.iter().any(|m| m.entity == ped)
    }

    pub(super) const fn new() -> Self {
        Self { boat: [0; 2], sailing: false, members: Vec::new(), pending: None, next: 0, report: 0, retry: [0; 2], variation: [0; 2] }
    }

    /// # Safety
    /// On the maker thread, before releasing this ship.
    pub(super) unsafe fn clear(&mut self, image: usize) {
        if self.boat == [0; 2] { return; }
        stretch::rig_crew(self.boat, Vec::new());
        if let Some(pending) = self.pending.take() {
            // Only one request may be outstanding, even across ship changes.
            *RETIRED.lock().unwrap_or_else(|e| e.into_inner()) = Some(pending);
        }
        for m in self.members.drain(..) {
            unsafe {
                remove(image, m.entity, m.model);
                forget(image, m.point);
            }
        }
        *self = Self::new();
    }

    /// # Safety
    /// On the maker thread. The boat is ours, h is radians and local is
    /// the passenger's forward, right and absolute floor height.
    pub(super) unsafe fn tick(&mut self, image: usize, maker: Maker, boat: Handle, plate: Handle, b: [f32; 3],
        h: f32, local: [f32; 3], security: bool, party: bool, sailing: bool, now: u64) {
        let enabled = [security, party];
        if boat != self.boat || !security && !party {
            unsafe { self.clear(image) };
        }
        if boat == [0; 2] || !security && !party || (self.sailing == sailing && now < self.next)
            || !h.is_finite() || !b.iter().chain(&local).all(|x| x.is_finite()) { return; }
        self.sailing = sailing;
        self.next = now + 200;
        if self.boat != boat {
            if !stretch::rig_crew(boat, Vec::new()) { return; }
            self.boat = boat;
        }

        let wanted = nearby(local, enabled, |post| self.members.iter().any(|m| m.post == post));
        // Unpublish departed posts before deleting their entities. A stale
        // or recycled handle must never be carried to the next destination.
        let mut gone = Vec::new();
        self.members.retain(|m| {
            let keep = wanted.contains(&m.post) && unsafe { live(image, m.entity, m.model) };
            if !keep { gone.push((m.entity, m.model, m.point)); }
            keep
        });
        // SAFETY: only handles validated above or from our own task below.
        unsafe {
            for m in &mut self.members {
                let [a, c] = m.entity;
                if m.thread != maker.thread {
                    call(image + SET_ENTITY_AS_MISSION_ENTITY, &[a, c, 1, 1]);
                    m.thread = maker.thread;
                }
                if m.point != [0; 2] && !exists(image, m.point) { m.point = [0; 2]; }
                let pause = pause_post(sailing, m.post.role, m.point != [0; 2]);
                if m.paused != pause {
                    m.paused = pause;
                    call(image + super::CLEAR_NOW, &[a, c, 0, 0]);
                    if !pause { m.start_idle(image); }
                    m.check_at = now + 2000;
                }
                if !pause && now >= m.check_at {
                    m.check_at = now + if sailing { 600 } else if m.post.role == Role::Party { 2000 } else { 8000 };
                    if call(image + staff::USING_SCENARIO, &[a, c, 0])[0] & 255 == 0 {
                        m.variation = m.variation.wrapping_add(1);
                        m.start_idle(image);
                    }
                }
            }
            let mut changed = !gone.is_empty();
            if let Some((post, model, entity)) = Request::poll(&mut self.pending, image, now) {
                if !live(image, entity, model) {
                    let i = post.role as usize;
                    self.retry[i] = now + 3000;
                    self.variation[i] = (self.variation[i] + 1) % post.models().len();
                    tracing::warn!("ship crew: {post:?} unavailable, trying another model");
                } else if !wanted.contains(&post) {
                    remove(image, entity, model);
                } else {
                    let mut m = Member { post, model, entity, thread: maker.thread, check_at: now + 8000,
                        variation: 0, point: [0; 2], paused: false };
                    m.point = m.moving_point(image, plate, b, h);
                    m.paused = pause_post(sailing, post.role, m.point != [0; 2]);
                    if post.role == Role::Party { m.check_at = now + 2000; }
                    m.arrive(image, b, h);
                    self.members.push(m);
                    changed = true;
                }
            }
            if changed {
                let mounted = stretch::rig_crew(boat, self.members.iter().map(Member::mount).collect());
                for (entity, model, point) in gone {
                    remove(image, entity, model);
                    forget(image, point);
                }
                if !mounted {
                    self.clear(image);
                    return;
                }
                tracing::info!("ship crew: {} nearby posts occupied", self.members.len());
            }
            if now >= self.report {
                self.report = now + 5000;
                if super::super::switch("LARP_CRUISE_WALK").as_deref() == Some("1") {
                    let party = self.members.iter().filter(|m| m.post.role == Role::Party).count();
                    let security = self.members.len() - party;
                    let dancing = self.members.iter().filter(|m| m.post.role == Role::Party
                        && call(image + staff::USING_SCENARIO, &[m.entity[0], m.entity[1], 0])[0] & 255 != 0).count();
                    tracing::info!("ship crew: security {security} party {party} dancing {dancing}");
                }
            }
            if self.pending.is_some() || self.members.len() >= wanted.len()
                || RETIRED.lock().unwrap_or_else(|e| e.into_inner()).is_some() { return; }
            let post = wanted.into_iter()
                .filter(|p| self.retry[p.role as usize] <= now && !self.members.iter().any(|m| m.post == *p))
                .min_by_key(|p| self.members.iter().filter(|m| m.post.role == p.role).count());
            let Some(post) = post else { return };
            let i = post.role as usize;
            let Some(model) = post.model(image, self.variation[i]) else {
                self.retry[i] = now + 30_000;
                return;
            };
            let [x, y, z, turn] = post.at();
            let [u, v, _] = deck::world(b, h, [x, y], z);
            let at = [u, v, z, h.to_degrees() + turn];
            if let Some((task, holder)) = staff::ask(image, maker, model, at) {
                self.pending = Some(Request { post, model, task, holder, since: now });
            } else {
                self.retry[i] = now + 2000;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{car, cash, levels::Stop, walkway};

    #[test]
    fn purchases_are_independent_and_share_a_bounded_roster() {
        let at = [-30., 10., super::super::PROMENADE_Z];
        for enabled in [[false, false], [true, false], [false, true], [true, true]] {
            let wanted = nearby(at, enabled, |_| false);
            assert!(wanted.len() <= LIMIT);
            for (i, post) in wanted.iter().enumerate() {
                assert!(enabled[post.role as usize]);
                assert!(!wanted[..i].contains(post));
            }
            for role in [Role::Security, Role::Party] {
                let count = wanted.iter().filter(|p| p.role == role).count();
                assert_eq!(count > 0, enabled[role as usize]);
                if enabled == [true, true] { assert_eq!(count, LIMIT / 2); }
            }
        }
    }

    #[test]
    fn underway_performers_can_start_and_resume_only_at_a_deck_point() {
        assert!(!pause_post(true, Role::Party, true));
        assert!(pause_post(true, Role::Party, false));
        assert!(pause_post(true, Role::Security, true));
        assert!(pause_post(true, Role::Security, false));
        for role in [Role::Party, Role::Security] {
            for linked in [false, true] { assert!(!pause_post(false, role, linked)); }
        }
    }

    #[test]
    fn underway_posts_keep_their_offsets_through_a_turn() {
        let boat = [123., -45., super::super::plate_z()];
        for &[fw, rt, z, _] in party::POSTS.iter().chain(security::POSTS) {
            for angle in [0., 1.44, -1.8, std::f32::consts::PI] {
                let at = deck::world(boat, angle, [fw, rt], z + ROOT);
                let [x, y, _] = deck::local(at, boat, angle);
                assert!((x - fw).hypot(y - rt) < 0.001);
                assert_eq!(at[2], z + ROOT);
            }
        }
    }

    #[test]
    fn changing_deck_retires_the_upper_roster_and_never_spawns_on_the_player() {
        let [x, y, z, _] = party::POSTS[0];
        let first = Post { role: Role::Party, index: 0 };
        assert!(!nearby([x, y, z], [true; 2], |_| false).contains(&first));
        assert!(nearby([x, y, z], [true; 2], |p| p == first).contains(&first));
        let lower = nearby([48., 6., super::super::car::HEIGHT], [true; 2], |_| true);
        assert!(!lower.is_empty());
        assert!(lower.iter().all(|p| p.at()[2] == super::super::car::HEIGHT));
        assert!(nearby([500., 0., z], [true; 2], |_| true).is_empty());
    }

    #[test]
    fn lower_crews_keep_the_stashes_free_and_share_the_roster() {
        for [f, r, z] in cash::SPOTS {
            if z > car::HEIGHT { continue; }
            let wanted = nearby([f, r, z], [true; 2], |_| false);
            for role in [Role::Security, Role::Party] {
                let mut same_deck = false;
                let mut count = 0;
                for p in wanted.iter().filter(|p| p.role == role) {
                    count += 1;
                    same_deck |= (p.at()[2] - z).abs() < 0.75;
                }
                assert!(same_deck && count <= LIMIT / 2, "{role:?} near {f}, {r}");
            }
            // Check the full plan, even posts suppressed by the 2 m spawn rule.
            for &[x, y, h, _] in security::POSTS.iter().chain(party::POSTS) {
                if (z - h).abs() < 0.75 {
                    assert!((x - f).hypot(y - r) >= 2., "post at {x}, {y} crowds stash {f}, {r}");
                }
            }
        }
    }

    #[test]
    fn lower_crews_leave_the_passenger_route_open_through_both_lifts() {
        // Follow the actual ShipBelow route, including both stair directions.
        let mut ride = car::Ride::Ready;
        let mut mark = Some(0);
        let mut stop = Stop::Top;
        let mut pos = [0.; 2];
        let mut rides = 0;
        for _ in 0..6000 {
            if let Some(next) = ride.arrive(stop) {
                stop = next;
                rides += 1;
                if rides == 4 { break; }
            }
            stop = walkway::nearest(pos, stop);
            if ride.advance(stop, pos, 100) { continue; }
            if stop == Stop::Cabins || walkway::lower(stop) {
                let height = walkway::height(stop, pos);
                for &[x, y, z, _] in security::POSTS.iter().chain(party::POSTS) {
                    if (height - z).abs() < 1. {
                        assert!((x - pos[0]).hypot(y - pos[1]) >= 1., "post at {x}, {y} crowds {pos:?}");
                    }
                }
            }
            let offset = stop.offset();
            let local = walkway::steer(stop, walkway::sub(pos, offset), [0.; 2], 0., 0.,
                100, &mut mark, walkway::INTERIOR_SURVEY, true);
            pos = walkway::add(offset, local);
        }
        assert_eq!(rides, 4, "stalled on {stop:?} at {pos:?}, mark {mark:?}");
    }
}
