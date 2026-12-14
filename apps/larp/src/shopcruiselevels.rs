//! Test-only copies of the surveyed deck 4 lobby and cabin corridor.
//! These are separate map pieces. Neither room brings along its floor collision.
use super::super::{GET_ENTITY_MODEL, IS_MODEL_IN_CDIMAGE, Prop, PropState, stretch};
use super::{
    DOES_EXIST, FREEZE, GET_COORDS, IS_PED_ON_FOOT, PLATE, PLATE_TOP, PROMENADE_Z, Rooms, SET_VISIBLE, World, call,
    deck, flat, mm3, place, put, unplace,
};

type Handle = [u64; 2];
pub(super) const LIFT: u8 = 4;
const LOBBY: f32 = 9.53;
// Both originals are on deck 4. Separate these copies vertically so there is
// room for the underside of the upper barge and the lower room's ceiling.
const CABINS: f32 = 18.60;

#[derive(Copy, Clone, Default, PartialEq, Debug)]
pub(super) enum Stop {
    #[default]
    Top,
    Lobby,
    Cabins,
}
impl Stop {
    fn next(self) -> Self {
        match self {
            Self::Top => Self::Lobby,
            Self::Lobby => Self::Cabins,
            Self::Cabins => Self::Top,
        }
    }
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Top => "promenade",
            Self::Lobby => "deck 4 lobby",
            Self::Cabins => "cabin corridor",
        }
    }
    fn floor(self) -> f32 {
        match self {
            Self::Top => PROMENADE_Z,
            Self::Lobby => LOBBY,
            Self::Cabins => CABINS,
        }
    }
    pub(super) fn inside(self) -> bool {
        self != Self::Top
    }
    pub(super) fn clamp(self, at: [f32; 2]) -> [f32; 2] {
        // Follow the central carpet. Open doorways have no neighbouring rooms yet.
        if self.inside() {
            [at[0].clamp(-3.0, 3.0), at[1].clamp(-0.95, 0.95)]
        } else {
            at
        }
    }
}

/// Each origin is a temporary spawn point, never a static harbour entity.
struct Piece {
    model: u64,
    origin: [f32; 3],
    loc: [f32; 3], // forward, right, world height
    handle: Handle,
    stop: Stop,
    floor: bool,
}

pub(super) struct Levels {
    pieces: Vec<Piece>,
    pub(super) at: Stop,
    since: u64,
    ready: bool,
}

pub(super) fn enabled() -> bool {
    super::port_copy() && super::super::switch("LARP_CRUISE_LEVELS").as_deref() == Some("1")
}

// Pivot differences from runs 689 and 842, rotated from the original
// heading of -15 degrees into room coordinates, keeping the carpet centred.
fn layout(plate: u64) -> [(Stop, u64, [f32; 3]); 6] {
    [
        (Stop::Lobby, plate, [0., 0., LOBBY - PLATE_TOP]),
        (Stop::Lobby, 0xc6d6_8a70_9ad6_e934, [0., 0., LOBBY + 1.47]),
        (Stop::Lobby, 0xb9cd_687a_390c_0f6b, [-0.081, -0.651, LOBBY + 1.47]),
        (Stop::Cabins, plate, [0., 0., CABINS - PLATE_TOP]),
        (Stop::Cabins, 0x914a_c741_cf19_cedb, [0., 0., CABINS + 1.47]),
        (Stop::Cabins, 0x8d3c_ad48_1f6a_b44b, [0., 0.228, CABINS + 1.35]),
    ]
}

impl Levels {
    /// Called once by the maker before it moves the player out of the port.
    pub(super) unsafe fn ask(image: usize, s: &mut Rooms, now: u64) -> Option<Self> {
        let plate = mm3(PLATE);
        let parts = layout(plate);
        for (_, key, _) in parts {
            if unsafe { call(image + IS_MODEL_IN_CDIMAGE, &[key])[0] & 255 == 0 } {
                tracing::warn!("ship levels: missing model {key:#x}, promenade only");
                return None;
            }
        }
        let mut pieces = Vec::with_capacity(parts.len());
        for (i, (stop, model, loc)) in parts.into_iter().enumerate() {
            let origin = [330. + 22. * i as f32, -275., 85.];
            s.props.push(Prop::new(model, origin, 0., true, None, u64::MAX, now));
            pieces.push(Piece {
                model,
                origin,
                loc,
                handle: [0; 2],
                stop,
                floor: model == plate,
            });
        }
        Some(Self {
            pieces,
            at: Stop::Top,
            since: now,
            ready: false,
        })
    }

    pub(super) fn expire(self, s: &mut Rooms, now: u64) {
        for p in s
            .props
            .iter_mut()
            .filter(|p| p.room.is_none() && p.extra.is_none() && p.until == u64::MAX)
        {
            if self
                .pieces
                .iter()
                .any(|part| part.origin == p.at && part.model == p.model)
            {
                p.until = now;
            }
        }
    }

    // All six handles must be live, distinct, and have the requested model.
    pub(super) unsafe fn mount(&mut self, image: usize, s: &Rooms, boat: Handle, now: u64) -> Result<bool, ()> {
        if self.ready {
            for piece in &self.pieces {
                if !unsafe { live(image, piece.handle, piece.model) } {
                    return Err(());
                }
            }
            return Ok(true);
        }
        if now.saturating_sub(self.since) > 15_000 {
            return Err(());
        }
        let mut mounts = Vec::with_capacity(self.pieces.len());
        for part in &mut self.pieces {
            let Some(p) = s.props.iter().find(|p| {
                p.at == part.origin
                    && p.model == part.model
                    && p.until == u64::MAX
                    && p.room.is_none()
                    && p.extra.is_none()
                    && p.state == PropState::Made
            }) else {
                return Ok(false);
            };
            let e = p.entity;
            // SAFETY: the rooms maker owns each matching temporary copy.
            unsafe {
                if !live(image, e, part.model) || mounts.iter().any(|&(held, _, _)| held == e) {
                    return Err(());
                }
            }
            part.handle = e;
            mounts.push((e, part.model, part.loc));
        }
        for part in &self.pieces {
            let [a, b] = part.handle;
            unsafe {
                call(image + FREEZE, &[a, b, 1]);
                if part.floor {
                    call(image + SET_VISIBLE, &[a, b, 0]);
                }
            }
            tracing::info!(
                "ship levels: mounted {} {:#x} {:x?} at {:?}",
                part.stop.title(),
                part.model,
                part.handle,
                part.loc
            );
        }
        if !stretch::rig_rooms(boat, mounts) {
            return Err(());
        }
        self.ready = true;
        Ok(true)
    }

    fn plate(&self, stop: Stop, top: Handle) -> Handle {
        self.pieces
            .iter()
            .find(|p| p.floor && p.stop == stop)
            .map_or(top, |p| p.handle)
    }

    pub(super) fn prompt(&self, pos: [f32; 3], mid: [f32; 3]) -> Option<(f32, String, u8)> {
        let d = flat(pos, mid);
        (self.ready && d < 9.5 && (pos[2] - self.at.floor() - 1.).abs() < 1.8)
            .then(|| (d, format!("Hold Y   Lift to the {}", self.at.next().title()), LIFT))
    }

    // Check the actual entities, including the room walls, against their
    // intended transforms. A command to position them is not evidence of motion.
    unsafe fn gap(&self, image: usize, stop: Stop, b: [f32; 3], h: f32) -> Option<(f32, f32)> {
        let mut error = 0.0_f32;
        let mut heading_error = 0.0_f32;
        for piece in self.pieces.iter().filter(|p| p.stop == stop) {
            let [a, c] = piece.handle;
            let xyz = unsafe {
                if !live(image, piece.handle, piece.model) {
                    return None;
                }
                let angle = f32::from_bits(call(image + super::GET_HEADING, &piece.handle)[0] as u32);
                if !angle.is_finite() {
                    return None;
                }
                let (sin, cos) = (angle - h).sin_cos();
                heading_error = heading_error.max(sin.atan2(cos).to_degrees().abs());
                unplace(&call(image + GET_COORDS, &[a, c, 1]))
            };
            let [f, r, z] = piece.loc;
            let want = deck::world(b, h, [f, r], z);
            let d = super::dist3(want, xyz);
            if !d.is_finite() {
                return None;
            }
            error = error.max(d);
        }
        Some((error, heading_error))
    }

    pub(super) unsafe fn recover(&self, image: usize, me: Handle, b: [f32; 3], h: f32, top: Handle) {
        if !self.at.inside() {
            return;
        }
        unsafe {
            let p = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
            if self.prompt(p, b).is_some()
                && call(image + IS_PED_ON_FOOT, &me)[0] & 255 != 0
                && call(image + deck::DEAD_OR_DYING, &[me[0], me[1], 1])[0] & 255 == 0
                && solid(image, top, b, PROMENADE_Z)
            {
                put(image, me, [b[0], b[1], PROMENADE_Z], h.to_degrees());
            }
        }
    }

    pub(super) unsafe fn ride(&mut self, image: usize, me: Handle, b: [f32; 3], h: f32, top: Handle) -> bool {
        let next = self.at.next();
        let to = next.floor();
        let plate = self.plate(next, top);
        // SAFETY: live player and rig handles on the maker thread. Only land
        // on the requested floor, never a room mesh or a different vessel.
        unsafe {
            let p = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
            if self.prompt(p, b).is_none()
                || call(image + IS_PED_ON_FOOT, &me)[0] & 255 == 0
                || call(image + deck::DEAD_OR_DYING, &[me[0], me[1], 1])[0] & 255 != 0
                || !self.gap(image, next, b, h).is_some_and(|(g, yaw)| g < 0.6 && yaw < 5.0)
                || !solid(image, plate, b, to)
            {
                tracing::warn!("ship levels: unsafe landing for {} at {b:.2?}", next.title());
                return false;
            }
            // SET_COORDS adds the player's root height. Supplying it again
            // leaves the player floating when the moving rig starts carrying.
            put(image, me, [b[0], b[1], to], h.to_degrees());
            // Start facing along the carpet instead of through the nearest
            // open lift door. The player controls the view after the fade.
            if next.inside() {
                call(image + super::super::CAM_CUT, &[super::f(0.), super::f(-12.)]);
            }
        }
        self.at = next;
        tracing::info!("ship levels: lift to {} at {b:.2?} floor {to:.2}", next.title());
        true
    }

    pub(super) unsafe fn measure(&self, image: usize, b: [f32; 3], h: f32, p: [f32; 3]) -> bool {
        if !self.at.inside() {
            return true;
        }
        let (gap, yaw) = unsafe { self.gap(image, self.at, b, h) }.unwrap_or((f32::INFINITY, f32::INFINITY));
        let height = p[2] - self.at.floor();
        tracing::info!(
            "ship levels: riding {} gap {gap:.3} player {p:.2?} height {height:.3} angle error {yaw:.3}",
            self.at.title()
        );
        gap < 1.0 && yaw < 5.0
    }
}

unsafe fn live(image: usize, e: Handle, model: u64) -> bool {
    unsafe {
        e != [0; 2] && call(image + DOES_EXIST, &e)[0] & 255 != 0 && call(image + GET_ENTITY_MODEL, &e)[0] == model
    }
}

unsafe fn solid(image: usize, floor: Handle, p: [f32; 3], z: f32) -> bool {
    // Also check the top plate on return. It belongs to the captain's rig,
    // so it is absent from the two room assemblies.
    unsafe {
        if !live(image, floor, mm3(PLATE)) {
            return false;
        }
        let at = unplace(&call(image + GET_COORDS, &[floor[0], floor[1], 1]));
        if !(flat(at, p) < 0.6 && (at[2] + PLATE_TOP - z).abs() < 0.2) {
            return false;
        }
    }
    let a = place([p[0], p[1], z + 0.7]);
    let b = place([p[0], p[1], z - 0.7]);
    let (mut hit, mut end, mut normal, mut entity) = ([0u64; 4], [0u64; 4], [0u64; 4], [0u64; 4]);
    // SAFETY: synchronous probe with full vector and entity output buffers.
    unsafe {
        let ray = call(image + super::super::LOS_PROBE, &[a[0], a[1], b[0], b[1], 511, 0, 0, 0])[0];
        let state = call(
            image + super::super::SHAPE_RESULT,
            &[
                ray,
                hit.as_mut_ptr() as u64,
                end.as_mut_ptr() as u64,
                normal.as_mut_ptr() as u64,
                entity.as_mut_ptr() as u64,
                0,
            ],
        )[0] as u32;
        let seen = [entity[0], entity[1]];
        let found = unplace(&end)[2];
        tracing::info!("ship levels: landing probe {state} expected {floor:x?} at {z:.2} got {seen:x?} at {found:.2}");
        state == 2 && hit[0] & 255 != 0 && seen == floor && (found - z).abs() < 0.25
    }
}

pub(super) fn walking(w: &World) -> (Stop, Handle, f32) {
    if let Some(l) = w.levels.as_ref().filter(|l| l.at.inside()) {
        (l.at, l.plate(l.at, w.plate), l.at.floor() - PLATE_TOP)
    } else {
        (Stop::Top, w.plate, super::plate_z())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinct_floors_clear_the_barge_above() {
        let parts = layout(42);
        let mut stop = Stop::Top;
        for lower in [Stop::Lobby, Stop::Cabins] {
            stop = stop.next();
            assert_eq!(stop, lower);
            let deck: Vec<_> = parts.iter().filter(|(s, _, _)| *s == stop).collect();
            assert_eq!(deck.len(), 3);
            assert_eq!(deck[0].1, 42);
            assert!((deck[0].2[2] + PLATE_TOP - stop.floor()).abs() < 0.001);
        }
        assert_eq!(stop.next(), Stop::Top);
        for (lower, upper) in [(LOBBY, CABINS), (CABINS, PROMENADE_Z)] {
            assert!(upper - PLATE_TOP - 2.16 > lower + 3.0);
        }
    }

    #[test]
    fn only_indoor_walking_is_restricted_to_the_corridor() {
        assert_eq!(Stop::Top.clamp([7., -4.]), [7., -4.]);
        assert_eq!(Stop::Cabins.clamp([7., -4.]), [3., -0.95]);
        assert_eq!(Stop::Lobby.clamp([-7., 4.]), [-3., 0.95]);
    }
}
