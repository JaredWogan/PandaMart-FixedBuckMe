//! On the captain's voyages the same frozen, level barge as at anchor
//! moves with the ship. A rigid attachment to the boat lost collision in
//! the first second. Keep the player's walking position on the barge,
//! advancing it with the left stick while the rig supplies the boat motion.

use super::super::{stretch, switch};
use super::{Addr, GET_COORDS, IS_PED_ON_FOOT, PLATE_TOP, World, call, flat, hold, put, remember, unplace};

const CAMERA_ROTATION: Addr = Addr(0x3cd_1fc0);
pub(super) const DEAD_OR_DYING: Addr = Addr(0x4bd_0030);

/// A point in the level deck's local axes. A turn with the ship is not a step.
fn local(p: [f32; 3], floor: [f32; 3], heading: f32) -> [f32; 3] {
    let (s, c) = heading.sin_cos();
    let (x, y) = (p[0] - floor[0], p[1] - floor[1]);
    [-s * x + c * y, c * x + s * y, p[2] - floor[2] - PLATE_TOP]
}

/// The inverse of local, with the height left to on-foot physics.
pub(in crate::shoprooms) fn world(boat: [f32; 3], h: f32, [forward, right]: [f32; 2], z: f32) -> [f32; 3] {
    let (s, c) = h.sin_cos();
    [boat[0] - s * forward + c * right, boat[1] + c * forward + s * right, z]
}

/// Directions in the title use radians, positive anticlockwise from north.
/// Resolve the stick in camera space, then rotate it into the deck's axes.
fn step(at: [f32; 2], [x, y]: [f32; 2], camera: f32, h: f32, dt_ms: u64) -> [f32; 2] {
    let reach = x.hypot(y);
    if !reach.is_finite() || reach <= 0.18 || !camera.is_finite() || !h.is_finite() {
        return at;
    }
    let (s, c) = (camera - h).sin_cos();
    let strength = (reach.min(1.0) - 0.18) / 0.82;
    let scale = 1.6 * strength * (dt_ms.min(120) as f32 * 0.001) / reach;
    let delta = [(c * y + s * x) * scale, (c * x - s * y) * scale];
    // Stay near the centre of the collision plate. A player already
    // outside these bounds may walk back in without a snap to the edge.
    let mut next = at;
    for (i, limit) in [8.0f32, 4.5].into_iter().enumerate() {
        next[i] = (at[i] + delta[i]).clamp(at[i].min(-limit), at[i].max(limit));
    }
    next
}

pub(super) struct Watch {
    at: [f32; 2],
    last: u64,
    sample: ([f32; 3], u64),
    next_log: u64,
    trace: bool,
    plate_z: f32,
}

impl Watch {
    /// Use the actual player and floor read back from the game. Targets
    /// supplied to the rig alone cannot verify movement or footing.
    fn check(&mut self, b: [f32; 3], floor: [f32; 3], p: [f32; 3], now: u64) -> Option<&'static str> {
        if !floor.iter().chain(p.iter()).all(|v| v.is_finite()) {
            return Some("invalid place");
        }
        if flat(b, floor) > 3.0 || (floor[2] - self.plate_z).abs() > 1.8 {
            return Some("deck out of line");
        }
        if p[2] < -0.15 || p[2] > 4.5 {
            return Some("lost footing");
        }
        let elapsed = now.saturating_sub(self.sample.1);
        let distance = flat(p, self.sample.0);
        if elapsed >= 500 {
            self.sample = (p, now);
            // At 6 m/s an unsupported walker slips 3 m in half a second.
            // Allow movement at walking pace and some error between frames.
            if distance > 0.45 + 0.004 * elapsed as f32 {
                return Some("sliding on deck");
            }
        }
        None
    }
}

pub(super) fn release(w: &mut World) {
    if w.walk.take().is_some() {
        stretch::rig_walk(w.boat, None);
        tracing::info!("cruise deck: back on the level plate");
    }
}

/// Called only on deck during the captain's open-water legs. Caller
/// supplies the live player, boat and plate on the maker thread.
pub(super) unsafe fn walk(image: usize, w: &mut World, me: [u64; 2], b: [f32; 3], h: f32, p: [f32; 3], now: u64) {
    if w.walk_failed {
        return;
    }
    let (stop, e, plate_z) = super::levels::walking(w);
    let v = w.boat;
    // SAFETY: live handles on the script thread, as in the ship's tick.
    unsafe {
        let floor = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
        let point = local(p, floor, h);
        if w.walk.is_none() {
            let setting = switch("LARP_CRUISE_WALK");
            if setting.as_deref() == Some("0") || image + CAMERA_ROTATION == 0 {
                w.walk_failed = true;
                tracing::info!("cruise deck: original rig selected");
                return;
            }
            // A lift can still report the old position on its first tick.
            if flat(p, b) > 16.0 || (point[2] - 1.0).abs() > 2.0 || b[2].abs() > 2.0 || !point.iter().all(|v| v.is_finite()) {
                return;
            }
            let at = [point[0], point[1]];
            if !stretch::rig_walk(v, Some((at, plate_z))) {
                return;
            }
            w.walk = Some(Watch { at, plate_z, last: now, sample: (point, now), next_log: now, trace: setting.as_deref() == Some("1") });
            tracing::info!("cruise deck: walking on the level floor");
        }
        let Some(watch) = &mut w.walk else { return };
        let mut failure = watch.check(b, floor, point, now);
        let dt = now.saturating_sub(watch.last);
        watch.last = now;
        let stick = if crate::shopclock::standing() { [0.0; 2] } else { larp_hle::settings::shop::walk_stick() };
        // As for a placed entity, a vector is two cells (x|y, z).
        let yaw = unplace(&call(image + CAMERA_ROTATION, &[2]))[2];
        let camera = if yaw.abs() > std::f32::consts::TAU + 0.01 { yaw.to_radians() } else { yaw };
        if failure.is_none() {
            watch.at = stop.clamp(step(watch.at, stick, camera, h, dt));
            if !stretch::rig_walk(v, Some((watch.at, plate_z))) {
                failure = Some("deck unavailable");
            }
        }
        if failure.is_some() || now >= watch.next_log {
            watch.next_log = now + if watch.trace { 1000 } else { 15_000 };
            if super::port_copy() {
                let ship = unplace(&call(image + GET_COORDS, &[w.ship[0], w.ship[1], 1]));
                let yaw = f32::from_bits(call(image + super::GET_HEADING, &w.ship)[0] as u32);
                // Recover the deck position from the observed hull pose alone.
                let heading = yaw - super::PORT_TURN.to_radians();
                let contact = world(ship, heading, super::PORT_OFFSET.map(|v| -v), ship[2] + super::PROMENADE_Z - super::PORT_ORIGIN_Z);
                let gap = flat(contact, floor);
                let feet = p[2] - (plate_z + PLATE_TOP);
                if let Some(l) = &w.levels {
                    if !l.measure(image, b, h, p) { failure = Some("room out of line"); }
                }
                let model = call(image + super::super::GET_ENTITY_MODEL, &w.ship)[0];
                let foot = call(image + IS_PED_ON_FOOT, &me)[0] & 255 != 0;
                tracing::info!("port voyage: hull {model:#x} {:?} at {ship:.2?} yaw {:.1} gap {gap:.3} player height {feet:.3} on foot {foot}", w.ship, yaw.to_degrees());
            }
            tracing::info!("cruise deck: boat ({:.1} {:.1}) heading {:.1}, plate ({:.2} {:.2} {:.2}), player forward {:.2} right {:.2} above {:.2}, stick {:.2} {:.2}, camera raw {yaw:.3}, target {:.2} {:.2}", b[0], b[1], h.to_degrees(), floor[0], floor[1], floor[2], point[0], point[1], point[2], stick[0], stick[1], watch.at[0], watch.at[1]);
        }
        if let Some(why) = failure {
            hold(image, v);
            release(w);
            w.walk_failed = true;
            w.voyage = None;
            w.progress = None;
            remember(b, h);
            // Only catch a nearby walker. Never pull a departed player,
            // a vehicle, or a character in a death transition onto the ship.
            if flat(p, b) < 24.0 && p[2] > plate_z - 5.0
                && call(image + IS_PED_ON_FOOT, &me)[0] & 0xff != 0
                && call(image + DEAD_OR_DYING, &[me[0], me[1], 1])[0] & 0xff == 0
            {
                if let Some(l) = &mut w.levels { l.at = super::levels::Stop::Top; }
                put(image, me, [b[0], b[1], super::plate_z() + PLATE_TOP + 1.2], h.to_degrees());
            }
            w.notice = Some(("The captain stopped the ship. Choose a destination again to sail without walking.".to_owned(), now + 7000));
            tracing::warn!("cruise deck: stopped and restored the original rig ({why})");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use super::super::{PLATE_Z, PORT_OFFSET, PORT_TURN, PORT_ORIGIN_Z};

    #[test]
    fn port_promenade_stays_over_the_plate_while_turning() {
        let center = [424.0, -254.0, 0.0];
        for angle in [270_f32, 0., 60., 180., 359.5] {
            let h = angle.to_radians();
            let pivot = world(center, h, PORT_OFFSET, PORT_ORIGIN_Z);
            if angle == 270.0 {
                assert!(flat(pivot, [390.0, -262.0, 0.0]) < 0.001);
                assert_eq!(angle + PORT_TURN, 114.0);
            }
            assert!(flat(world(pivot, h, [34., -8.], 0.), center) < 0.001);
        }
    }

    const PLATE: [f32; 3] = [0.0, 0.0, PLATE_Z];

    fn watch() -> Watch {
        Watch { at: [0.0; 2], last: 0, sample: ([0.0, 0.0, 0.9], 0), next_log: 0, trace: false, plate_z: PLATE_Z }
    }

    #[test]
    fn passenger_can_walk_three_metres_during_a_thirty_second_crossing() {
        let mut watch = watch();
        for step in 1..=60 {
            let x = step as f32 * 3.0;
            let floor = [x, 0.0, PLATE_Z];
            let walked = ((step as f32 - 24.0) * 0.75).clamp(0.0, 3.0);
            let p = local([x + walked, 0.0, PLATE_Z + PLATE_TOP + 0.9], floor, -std::f32::consts::FRAC_PI_2);
            assert_eq!(watch.check([x, 0.0, 0.0], floor, p, step * 500), None);
        }
        assert!((watch.sample.0[0] - 3.0).abs() < 0.001);
    }

    #[test]
    fn turning_does_not_count_as_sliding() {
        let mut watch = watch();
        watch.sample.0 = [5.0, 2.0, 0.9];
        let point = local([-5.0, 2.0, PLATE_Z + 2.9], PLATE, std::f32::consts::FRAC_PI_2);
        assert_eq!(watch.check([0.0; 3], PLATE, point, 500), None);
    }

    #[test]
    fn slipping_or_falling_stops_the_ship() {
        assert_eq!(watch().check([0.0; 3], PLATE, [-3.0, 0.0, 0.9], 500), Some("sliding on deck"));
        assert_eq!(watch().check([0.0; 3], PLATE, [0.0, 0.0, -0.3], 50), Some("lost footing"));
        assert_eq!(watch().check([5.0, 0.0, 0.0], PLATE, [0.0, 0.0, 0.9], 50), Some("deck out of line"));
        assert_eq!(watch().check([0.0; 3], PLATE, [f32::NAN; 3], 50), Some("invalid place"));
    }

    #[test]
    fn camera_relative_steps_survive_turns_and_idle_input() {
        let mut at = [0.0; 2];
        let boat = [1487.9, -2318.2, 0.4];
        for frame in 0..80 {
            let h = frame as f32 * 0.01;
            at = step(at, [0.0, 1.0], h, h, 50);
            let p = world(boat, h, at, 31.0);
            let on_floor = local(p, [boat[0], boat[1], PLATE_Z], h);
            assert!((on_floor[0] - at[0]).abs() < 0.001 && on_floor[1].abs() < 0.001);
        }
        assert!((at[0] - 6.4).abs() < 0.001);
        assert_eq!(step(at, [0.12, 0.0], 2.0, 0.0, 50), at);
        let left = step(at, [0.0, 1.0], std::f32::consts::FRAC_PI_2, 0.0, 50);
        assert!(left[1] < 0.0);
    }

    #[test]
    fn a_hitch_or_full_stick_never_crosses_the_edge() {
        let edge = [8.0, 4.5];
        assert_eq!(step(edge, [1.0, 1.0], 0.0, 0.0, 5000), edge);
        let inside = step(edge, [-1.0, -1.0], 0.0, 0.0, 5000);
        assert!((edge[0] - inside[0]).hypot(edge[1] - inside[1]) < 0.2);
        assert_eq!(step([10.0, 0.0], [0.0, 1.0], 0.0, 0.0, 50), [10.0, 0.0]);
    }
}
