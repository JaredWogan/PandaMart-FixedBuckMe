//! The maker checks collision and sends commands roughly every 100 ms.
//! Apply only already checked motion between those commands. All pieces
//! of a moving floor, the passenger and the car share one frame sample.
use super::Walk;

#[derive(Default)]
pub(super) struct Motion {
    stride: Option<(Walk, Option<Walk>, Walk)>,
    sent: u64,
    span: u64,
    rudder: Option<(f32, f32, u64)>,
    frame: u64,
    sample_frame: Option<u32>,
    fallback_at: u64,
    missed_frames: u64,
    helm: Option<(u32, [f32; 3], f32)>,
    recent: [[f32; 3]; 5],
    input: Option<([f32; 2], u64)>,
    idle: Option<(Walk, f32, u64)>,
    facing: Option<(f32, f32)>,
}

// Only the connected forward cabin uses an enclosed, positive
// deck offset. A moving car is also enclosed, but still needs the shaft.
pub(super) fn on_cabin_landing(walk: Option<Walk>) -> bool {
    walk.is_some_and(|w| w.enclosed && !w.riding && w.car.is_some()
        && w.support.is_some() && w.offset[0] > 0.)
}

fn position(w: Walk) -> [f32; 2] {
    [w.offset[0] + w.step[0], w.offset[1] + w.step[1]]
}

// Rotate around the actual hinge, toward the lobby. Keep the door open
// until both the passenger and trailing camera have cleared the jamb.
pub(super) fn door_angle(model: u64, passenger: Option<Walk>) -> f32 {
    let (x, y, turn, lower) = match model {
        super::STAIR_DOOR => (-116.274, 1.129, -90., true),
        super::GLASS_LEFT => (-117.40, -4.956, 90., false),
        super::GLASS_RIGHT => (-117.40, -4.956, -90., false),
        _ => return 0.,
    };
    let Some(w) = passenger.filter(|w| w.enclosed == lower && !w.riding && w.support.is_some()) else {
        return 0.;
    };
    let [f, r] = position(w);
    let distance = (f - x).hypot(r - y);
    let t = ((4.2 - distance) / 1.65).clamp(0., 1.);
    turn * t * t * (3. - 2. * t)
}

fn distance(a: Walk, b: Walk) -> f32 {
    let [u, v] = position(a);
    let [x, y] = position(b);
    (x - u).hypot(y - v).hypot(b.z - a.z)
}

fn blend(a: Walk, mut b: Walk, t: f32) -> Walk {
    let lerp = |x: f32, y: f32| x + (y - x) * t;
    // The deck origin can change at an on-foot handoff.
    for (i, start) in position(a).into_iter().enumerate() {
        b.step[i] = lerp(start - b.offset[i], b.step[i]);
    }
    b.z = lerp(a.z, b.z);
    if let (Some((_, x)), Some((_, y))) = (a.car, &mut b.car) {
        *y = lerp(x, *y);
    }
    b
}

impl Motion {
    // Multiple scripts can call the rig in one render frame. A wall-clock
    // throttle can emit two sets of lights on one pass and none on the
    // next. Shared frame numbers keep light and transform updates in step.
    pub(super) fn begin_frame(&mut self, id: Option<u32>, now: u64) -> bool {
        if let Some(id) = id {
            if let Some(previous) = self.sample_frame {
                let gap = id.wrapping_sub(previous);
                if gap == 0 { return false; }
                if gap > 1 && gap < 1000 { self.missed_frames += u64::from(gap - 1); }
            }
        } else if now < self.fallback_at {
            return false;
        }
        self.sample_frame = id;
        self.fallback_at = now + 3;
        true
    }

    pub(super) fn missed(&self) -> u64 { self.missed_frames }

    // Use a wider boundary on the way out to avoid toggling a model as
    // a player takes short steps at the room transition. World coordinates
    // shift during a turn, so measure this in hull axes on both landings.
    pub(super) fn overlaps_exterior(&self, walk: Option<Walk>, hidden: bool) -> bool {
        let Some(w) = walk else { return false };
        if !w.enclosed || w.riding || w.support.is_none() { return false; }
        // The sealed exterior intersects the carpet in the forward
        // hall and covers the recessed ceiling in the aft lift lobby.
        // Keep the actual car, both room shells and their fittings.
        if on_cabin_landing(Some(w)) || (w.car.is_some() && w.offset == super::AFT_LOBBY) {
            return true;
        }
        let [f, r] = position(w);
        let pad = if hidden { 0.75 } else { 0. };
        (-120. - pad..=-103. + pad).contains(&f) && (-3. - pad..=5. + pad).contains(&r)
    }

    // Average six *accepted* poses. Spreading each physical increment over
    // six callbacks also damps irregular physics ticks with consecutive IDs.
    // Store short deltas in hull-independent world axes, avoiding sums of
    // large map coordinates and interpolation through north. This is a
    // finite history: after five still frames there is exactly zero debt.
    pub(super) fn display_pose(&mut self, b: [f32; 3], h: f32) -> ([f32; 3], f32) {
        let old = self.helm;
        self.helm = self.sample_frame.map(|id| (id, b, h));
        let Some((id, (previous, at, yaw))) = self.sample_frame.zip(old) else {
            self.recent = [[0.; 3]; 5];
            return (b, h);
        };
        let gap = id.wrapping_sub(previous);
        let (dx, dy) = (b[0] - at[0], b[1] - at[1]);
        let (s, c) = (h - yaw).sin_cos();
        let turn = s.atan2(c);
        // Never sweep the ship across a teleport or a long stall.
        if !(1..=5).contains(&gap) || dx.hypot(dy) > 1.25 || turn.abs() > 2_f32.to_radians() {
            self.recent = [[0.; 3]; 5];
            return (b, h);
        }
        self.recent.rotate_right(1);
        self.recent[0] = [dx, dy, turn];
        let lag = |axis: usize| self.recent.iter().enumerate()
            .map(|(i, step)| step[axis] * (5 - i) as f32).sum::<f32>() / 6.;
        let (x, y, angle) = (lag(0), lag(1), lag(2));
        // Bound both axes together, inside the 3 m / 5 degree helm guard.
        // Do not interpolate the floor height or any local controller step.
        let scale = (x.hypot(y) / 1.35).max(angle.abs() / 3.0_f32.to_radians()).max(1.);
        ([b[0] - x / scale, b[1] - y / scale, b[2]], h - angle / scale)
    }

    // Hysteresis at the edge of the walk dead zone, then a short low pass
    // for small thumb tremors. Never delay a new intent, stop or reversal.
    pub(super) fn walk_input(&mut self, raw: [f32; 2], now: u64, active: bool) -> [f32; 2] {
        let prev = self.input.take().filter(|(_, t)| now.saturating_sub(*t) <= 75);
        let radius = raw[0].hypot(raw[1]);
        if !active || !radius.is_finite() || radius <= 0.18 || (prev.is_none() && radius < 0.205) {
            return [0.; 2];
        }
        let mut out = raw;
        if let Some((v, t)) = prev {
            let change = (raw[0] - v[0]).hypot(raw[1] - v[1]);
            if change < 0.12 && radius < 0.96 {
                let gain = 1. - (-(now.saturating_sub(t) as f32) / 26.).exp();
                for i in 0..2 { out[i] = v[i] + gain * (raw[i] - v[i]); }
            }
        }
        self.input = Some((out, now));
        out
    }

    // Tiny incremental turns can be lost if the game's animation still
    // reports the previous facing. Carry those fractions forward only
    // while the reading is unchanged. Honour an independent turn at once.
    pub(super) fn passenger_heading(&mut self, read: f32, delta: f32) -> Option<f32> {
        if !read.is_finite() { self.facing = None; return None; }
        let base = self.facing.filter(|&(last, _)| (last - read).abs() < 0.0001)
            .map_or(read, |(_, pending)| pending);
        let requested = base + delta;
        self.facing = Some((read, requested));
        Some(requested.rem_euclid(std::f32::consts::TAU))
    }

    // The moving floor supplies translation. Add just its change in yaw
    // to a stationary passenger. Release on movement or loss of contact.
    pub(super) fn deck_turn(&mut self, walk: Walk, h: f32, now: u64, grounded: bool, stick: [f32; 2]) -> Option<f32> {
        let previous = self.idle.take();
        let pending = self.facing.take();
        if !grounded || !h.is_finite() || !walk.rise.is_finite() || walk.rise.abs() > 0.001
            || stick[0].hypot(stick[1]) > 0.18 || !stick.iter().all(|v| v.is_finite()) {
            return None;
        }
        self.idle = Some((walk, h, now));
        let (last, old, time) = previous?;
        if now.saturating_sub(time) > 100 || last.support != walk.support || last.riding != walk.riding
            || distance(last, walk) > 0.001 { return None; }
        let (sin, cos) = (h - old).sin_cos();
        let delta = sin.atan2(cos);
        if delta.abs() > 1_f32.to_radians() { return None; }
        self.facing = pending;
        (delta.abs() > 1e-6).then_some(delta)
    }

    pub(super) fn publish(&mut self, applied: &mut Option<Walk>, goal: Option<Walk>, now: u64) {
        if applied.is_none() || goal.is_none() { self.helm = None; self.input = None; self.idle = None; self.facing = None; }
        let Some((a, b)) = applied.zip(goal).filter(|(a, b)| {
            a.support == b.support
                && (a.support.is_some() || (a.offset == b.offset && a.z == b.z))
                && a.car.map(|c| c.0) == b.car.map(|c| c.0)
                && (a.z - b.z).abs() < 0.5
                && (0..2).all(|i| (a.offset[i] + a.step[i] - b.offset[i] - b.step[i]).abs() < 0.5)
        }) else {
            // First contact, a lift transfer, a replaced plate or a release.
            self.stride = None;
            self.sent = now;
            *applied = goal;
            return;
        };
        self.span = now.saturating_sub(self.sent).clamp(12, 120);
        self.sent = now;
        // If a command interrupts the preceding step at a corner, finish
        // that approved segment first. A chord can clip a blocked cell.
        let via = self.stride.map(|(_, _, previous)| previous);
        self.stride = Some((a, via, b));
    }

    // Manual steps have already been checked at the current frame time.
    // Never replay a previous trial or elevator command on top of them.
    pub(super) fn direct(&mut self, applied: &mut Option<Walk>, step: Walk, now: u64) {
        self.sent = now;
        self.stride = None;
        *applied = Some(step);
    }

    pub(super) fn sample(&mut self, applied: &mut Option<Walk>, now: u64) {
        let Some((from, via, mut to)) = self.stride else { return };
        let elapsed = now.saturating_sub(self.sent);
        if elapsed < self.span {
            let t = elapsed as f32 / self.span as f32;
            to = if let Some(bend) = via {
                let first = distance(from, bend);
                let second = distance(bend, to);
                let travel = t * (first + second);
                if travel < first {
                    blend(from, bend, travel / first)
                } else if second > 0. {
                    blend(bend, to, (travel - first) / second)
                } else {
                    to
                }
            } else {
                blend(from, to, t)
            };
        } else {
            self.stride = None;
        }
        to.rise = applied.map_or(0., |p| (to.z - p.z).clamp(-0.35, 0.35));
        *applied = Some(to);
    }

    pub(super) fn steer(&mut self, order: Option<(f32, f32)>, now: u64) {
        if self.rudder.is_none() {
            self.frame = now;
        }
        self.rudder = order.filter(|(a, v)| a.is_finite() && v.is_finite())
            .map(|(a, v)| (a, v, now + 250));
    }

    pub(super) fn turn(&mut self, heading: f32, now: u64) -> Option<(f32, f32)> {
        let (aim, speed, until) = self.rudder?;
        if now > until {
            self.rudder = None;
            return None;
        }
        // Preserve the observed turn rate on the promenade regardless
        // of temporary changes to the maker's callback frequency.
        let dt = now.saturating_sub(self.frame).min(50);
        self.frame = now;
        let limit = 5_f32.to_radians() * dt as f32 / 1000.;
        let (s, c) = (aim - heading).sin_cos();
        let delta = s.atan2(c).clamp(-limit, limit);
        (delta.abs() > 1e-6).then_some((heading + delta, speed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_clock_emits_once_even_across_script_delays_and_wrap() {
        let mut m = Motion::default();
        assert!(m.begin_frame(Some(u32::MAX), 10));
        assert!(!m.begin_frame(Some(u32::MAX), 17));
        assert!(m.begin_frame(Some(0), 17));
        assert!(m.begin_frame(Some(1), 18));
        assert!(!m.begin_frame(Some(1), 26));
        assert_eq!(m.missed(), 0);
        assert!(m.begin_frame(Some(4), 50));
        assert_eq!(m.missed(), 2);
        assert!(!m.begin_frame(None, 51));
        assert!(m.begin_frame(None, 53));
        assert!(m.begin_frame(Some(5), 53));
    }

    fn show(m: &mut Motion, id: u32, xy: [f32; 2], h: f32) -> ([f32; 3], f32) {
        assert!(m.begin_frame(Some(id), 0));
        let b = [xy[0], xy[1], (id % 7) as f32];
        let pose = m.display_pose(b, h);
        assert_eq!(pose.0[2], b[2]);
        pose
    }

    #[test]
    fn skipped_callbacks_spread_travel_then_settle_exactly() {
        let mut m = Motion::default();
        let mut prev = 0.;
        for id in 0..=110 {
            if id <= 105 && id % 10 == 9 { continue; }
            let x = id.min(105) as f32 * 0.2;
            let at = show(&mut m, id, [x, 0.], 0.).0[0];
            assert!((0.0..=0.234).contains(&(at - prev)));
            assert!((0.0..=0.67).contains(&(x - at)));
            prev = at;
        }
        assert_eq!(m.missed(), 10);
        assert_eq!(prev, 21.);
    }

    #[test]
    fn aft_turn_handles_recorded_burst_and_north_without_a_triple_step() {
        let mut m = Motion::default();
        let mut last: Option<[f32; 2]> = None;
        for id in (21600..21619).chain([21619,21621,21623,21625,21627,21630,21632]).chain(21633..21649) {
            let t = (id-21600) as f32 / 60.;
            let yaw = (358. + 5. * t).rem_euclid(360.).to_radians();
            let (b,h) = show(&mut m, id, [0.,3.*t], yaw);
            let aft = [b[0]+117.5*h.sin(), b[1]-117.5*h.cos()];
            if let Some([x,y]) = last {
                assert!((aft[0]-x).hypot(aft[1]-y) < 0.393);
            }
            last = Some(aft);
            assert!((h-yaw).abs().to_degrees() < 0.497);
        }
    }

    #[test]
    fn stopping_after_a_gap_pays_the_exact_distance_without_overshoot() {
        let mut m = Motion::default();
        show(&mut m, u32::MAX, [0., 0.], -0.001);
        for id in 1..=9 {
            let (b, h) = show(&mut m, id, [0.4, 0.], 0.001);
            let fraction = id.min(6) as f32 / 6.;
            assert!((b[0] - 0.4 * fraction).abs() < 0.00001);
            assert!((h - (0.002 * fraction - 0.001)).abs() < 0.000001);
        }
    }

    #[test]
    fn analog_noise_is_rejected_but_starts_reversals_and_stops_are_immediate() {
        for dt in [8, 17, 33] {
            let mut m = Motion::default();
            for n in 0..40 {
                let v = if n % 2 == 0 { 0.17 } else { 0.19 };
                assert_eq!(m.walk_input([0.,v], n*dt, true), [0.,0.]);
            }
            assert_eq!(m.walk_input([0.45,0.],40*dt,true), [0.45,0.]);
            for n in 41..80 {
                let v = if n%2 == 0 { 0.42 } else { 0.48 };
                let x = m.walk_input([v,0.],n*dt,true)[0];
                assert!((x-0.45).abs() < 0.023);
            }
            assert_eq!(m.walk_input([-0.45,0.],80*dt,true), [-0.45,0.]);
            assert_eq!(m.walk_input([0.,0.],81*dt,true), [0.;2]);
            assert_eq!(m.walk_input([0.,1.],82*dt,true), [0.,1.]);
            assert_eq!(m.walk_input([0.,0.19],82*dt+90,true), [0.;2]);
            assert_eq!(m.walk_input([0.,1.],83*dt,false), [0.;2]);
            assert_eq!(m.walk_input([0.,f32::NAN],84*dt,true), [0.;2]);
        }
    }

    #[test]
    fn teleports_long_stalls_and_releases_drop_all_deferred_travel() {
        for (id, x, h, release) in [(3, 20., 0., false), (3, 0.6, 1., false),
                                    (8, 0.6, 0., false), (3, 0.6, 0., true)] {
            let mut m = Motion::default();
            show(&mut m, 0, [0., 0.], 0.);
            show(&mut m, 2, [0.4, 0.], 0.);
            if release { m.publish(&mut Some(target(0., 0.)), None, 30); }
            for n in id..id + 5 {
                let (b, angle) = show(&mut m, n, [x, 0.], h);
                assert_eq!((b[0], angle), (x, h));
            }
        }
    }

    fn target(x: f32, z: f32) -> Walk {
        Walk {
            offset: [0.; 2], step: [x, 0.], z, enclosed: true, support: Some([1, 2]),
            followers: [[0; 2]; 4], rise: 0., car: Some(([3, 4], z + 2.)), riding: true,
        }
    }

    #[test]
    fn idle_turn_preserves_facing_relative_to_rail_in_both_directions() {
        let mut m = Motion::default();
        let w = target(-51., 34.78);
        let mut facing = 1.3;
        for id in 0..=240 {
            let degrees = 355. + (120. - (id as f32 - 120.).abs()) * 0.075;
            let h = degrees.to_radians().rem_euclid(std::f32::consts::TAU);
            if id == 50 { facing += 0.4; } // player turns independently
            facing += m.deck_turn(w, h, id * 16, true, [0., 0.]).unwrap_or(0.);
            let wanted = 1.3 + (degrees - 355.).to_radians() + if id >= 50 { 0.4 } else { 0. };
            assert!((facing - wanted).abs() < 0.00002);
        }
    }

    #[test]
    fn facing_survives_delayed_readback_but_respects_an_independent_turn() {
        let mut m = Motion::default();
        for i in 1..=10 {
            let requested = m.passenger_heading(0., -0.05_f32.to_radians()).unwrap();
            assert!((requested.to_degrees() - (360. - i as f32 * 0.05)).abs() < 0.001);
        }
        let face = m.passenger_heading(0.4, 0.001).unwrap();
        assert!((face - 0.401).abs() < 0.00001);
        assert_eq!(m.passenger_heading(f32::NAN, 0.), None);
    }

    #[test]
    fn idle_turn_releases_on_input_airborne_steps_or_discontinuities() {
        let mut m = Motion::default();
        let w = target(-51., 34.78);
        let zero = [0.; 2];
        assert_eq!(m.deck_turn(w, 0., 0, true, zero), None);
        assert_eq!(m.deck_turn(w, 0.001, 17, true, [0.3, 0.]), None);
        assert_eq!(m.deck_turn(w, 0.002, 34, true, zero), None);
        assert_eq!(m.deck_turn(w, 0.003, 51, false, zero), None);
        assert_eq!(m.deck_turn(w, 0.004, 68, true, zero), None);
        assert_eq!(m.deck_turn(w, 0.005, 200, true, zero), None);
        assert_eq!(m.deck_turn(w, 1., 220, true, zero), None);
        assert_eq!(m.deck_turn(target(-50.95,34.78), 1.001, 237, true, zero), None);
        m.publish(&mut Some(w), None, 239);
        assert_eq!(m.deck_turn(w, 1.002, 254, true, zero), None);
    }

    #[test]
    fn glass_doors_only_open_on_the_upper_floor() {
        let mut w = target(-117.5, 34.78);
        w.riding = false;
        w.step[1] = -4.955;
        assert_eq!(door_angle(super::super::GLASS_LEFT, Some(w)), 0.);
        w.enclosed = false;
        assert_eq!(door_angle(super::super::GLASS_LEFT, Some(w)), 90.);
        assert_eq!(door_angle(super::super::GLASS_RIGHT, Some(w)), -90.);
        assert_eq!(door_angle(super::super::STAIR_DOOR, Some(w)), 0.);
    }

    #[test]
    fn door_is_clear_before_crossing_from_either_side() {
        let mut w = target(-116.274, 7.55);
        w.step[1] = 1.129;
        assert_eq!(door_angle(super::super::STAIR_DOOR, Some(w)), 0.);
        w.riding = false;
        for sign in [-1., 1.] {
            let mut previous = -90.;
            for i in 0..=45 {
                w.step[0] = -116.274 + sign * i as f32 * 0.1;
                let angle = door_angle(super::super::STAIR_DOOR, Some(w));
                if i <= 25 { assert_eq!(angle, -90.); }
                assert!(angle >= previous && angle - previous < 9.);
                previous = angle;
            }
            assert_eq!(previous, 0.);
        }
    }

    #[test]
    fn cabin_casing_is_restored_during_rides_and_on_other_floors() {
        let mut w = target(0., 7.55);
        w.offset = [47.304, 10.496];
        let m = Motion::default();
        assert!(!on_cabin_landing(Some(w)));
        assert!(!m.overlaps_exterior(Some(w), true));
        w.riding = false;
        assert!(on_cabin_landing(Some(w)));
        assert!(m.overlaps_exterior(Some(w), false));
        w.enclosed = false;
        assert!(!m.overlaps_exterior(Some(w), true));
        assert!(!on_cabin_landing(Some(w)));
        w.enclosed = true;
        w.offset = super::super::AFT_LOBBY;
        assert!(!on_cabin_landing(Some(w)));
        assert!(!on_cabin_landing(None));
    }

    #[test]
    fn both_lower_lift_halls_clear_the_exterior_until_departure() {
        let m = Motion::default();
        for offset in [super::super::AFT_LOBBY, [47.304, 10.496]] {
            let mut w = target(0., 7.55);
            w.riding = false;
            w.offset = offset;
            assert!(m.overlaps_exterior(Some(w), false));
            w.riding = true;
            assert!(!m.overlaps_exterior(Some(w), true));
            w.riding = false;
            w.support = None;
            assert!(!m.overlaps_exterior(Some(w), true));
        }
    }

    #[test]
    fn hull_returns_before_lift_and_when_leaving_the_lower_deck() {
        let m = Motion::default();
        let mut w = target(-112., 7.);
        w.riding = false;
        w.step[1] = 1.125;
        assert!(m.overlaps_exterior(Some(w), false));
        // The same stair point in the passage coordinate frame.
        w.offset = [-100.5, -0.5];
        w.step = [-17., 5.8];
        assert!(m.overlaps_exterior(Some(w), true));
        assert!(!m.overlaps_exterior(Some(w), false));
        w.step[1] = 8.;
        assert!(!m.overlaps_exterior(Some(w), true));
        w.step[1] = 2.;
        assert!(m.overlaps_exterior(Some(w), false));
        w.riding = true;
        assert!(!m.overlaps_exterior(Some(w), true));
        w.riding = false;
        w.enclosed = false;
        assert!(!m.overlaps_exterior(Some(w), true));
        assert!(!m.overlaps_exterior(None, true));
    }

    #[test]
    fn each_frame_shares_the_same_step_and_vertical_delta() {
        let mut motion = Motion::default();
        let mut p = None;
        motion.publish(&mut p, Some(target(0., 7.)), 100);
        let mut end = target(0.16, 7.29);
        end.offset[0] = -100.;
        end.step[0] += 100.;
        motion.publish(&mut p, Some(end), 200);
        for n in 1..=5 {
            motion.sample(&mut p, 200 + 20 * n);
            let at = p.unwrap();
            assert!((at.step[0] + at.offset[0] - 0.032 * n as f32).abs() < 0.00002);
            assert!((at.rise - 0.058).abs() < 0.00001);
            assert!((at.car.unwrap().1 - at.z - 2.).abs() < 0.00001);
        }
        motion.publish(&mut p, Some(target(0.32, 7.5)), 300);
        motion.publish(&mut p, None, 310);
        motion.sample(&mut p, 380);
        assert!(p.is_none());
    }

    #[test]
    fn a_corner_keeps_the_last_approved_cell_even_on_an_early_command() {
        for support in [None, Some([1, 2])] {
            let mut motion = Motion::default();
            let mut p = None;
            let point = |x, y| Some(Walk { support, step: [x, y], ..target(0., 7.) });
            motion.publish(&mut p, point(-116.610, 1.24), 100);
            motion.publish(&mut p, point(-116.751, 1.24), 210);
            motion.sample(&mut p, 310);
            motion.publish(&mut p, point(-116.751, 1.40), 310);
            motion.sample(&mut p, 330);
            let [x, y] = p.unwrap().step;
            assert!(x < -116.75 && y > 1.25 && y < 1.30);
        }
    }

    #[test]
    fn turn_is_time_based_across_north_and_expires() {
        for period in [10, 20, 40] {
            let mut motion = Motion::default();
            motion.steer(Some((1_f32.to_radians(), 3.)), 0);
            let mut h = 359_f32.to_radians();
            for ms in (period..=200).step_by(period as usize) {
                let (next, speed) = motion.turn(h, ms).unwrap();
                assert_eq!(speed, 3.);
                h = next;
            }
            assert!((h.to_degrees() - 360.).abs() < 0.001);
            assert!(motion.turn(h, 251).is_none());
            motion.steer(Some((1., 12.)), 300);
            motion.steer(None, 320);
            assert!(motion.turn(h, 330).is_none());
        }
    }
}
