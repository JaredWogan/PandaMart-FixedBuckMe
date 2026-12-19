//! Measured locomotion in the local frame of the last *displayed* hull.
//! The passenger owns their walking animation, speed, heading and controls.
//! The two solid supports take turns. Never recenter one beneath its occupant.
use super::super::{Mode, WORLD, levels::Stop};
use super::*;
use std::sync::{Mutex, OnceLock};

type Entity = [u64; 2];
const PAD: Stop = Stop::Outside(5);
pub(in crate::shoprooms) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        walkway::enabled()
            && switch("LARP_TEST_DND").as_deref() == Some("1")
            && switch("LARP_CRUISE_NATIVE_ROUTES").as_deref() == Some("1")
            && switch("LARP_CRUISE_TEST").is_some()
            && switch("LARP_STRETCH").is_none()
    })
}
struct Entry {
    name: String,
    stop: Stop,
    at: [f32; 2],
}
static NEXT: Mutex<Option<Entry>> = Mutex::new(None);

// Only the private harness can board a new station. A single placement
// between trials keeps setup separate from the movement being measured.
pub(in crate::shoprooms) fn request(text: &str) {
    if !enabled() {
        return;
    }
    let mut fields = text.split(':');
    let name = fields.next().unwrap_or("");
    let (stop, mut at) = match name {
        "helm" | "longtrack" => (Stop::Top, [-30., -4.5]),
        "lobby" => (Stop::Lobby, [-117.5, 2.25]),
        "cabins" => (Stop::Cabins, [47.304, 5.5]),
        "passage" => (Stop::Passage, [-106.75, 3.375]),
        "stairs" => (Stop::Outside(0), [8.25, 8.75]),
        "theatre" => (Stop::Outside(1), [19.6, 10.5]),
        "track" => (Stop::Outside(2), [27.25, 24.5]),
        "sun" => (Stop::Outside(3), [-112.5, 6.75]),
        "pool" => (Stop::Outside(4), [-144.25, 8.5]),
        "pad" => (PAD, [110.4, 10.45]),
        "lowerstairs" => (Stop::Lobby, [-115.8, 1.125]),
        "lift" => (Stop::Lobby, [-123.32, 13.]),
        "forelift" => (Stop::Cabins, [42.62, 13.]),
        "finish" => (Stop::Top, [0.; 2]),
        _ => return,
    };
    if let (Some(a), Some(b)) = (fields.next(), fields.next()) {
        let (Ok(x), Ok(y)) = (a.parse::<f32>(), b.parse::<f32>()) else {
            return;
        };
        if (at[0] - x).hypot(at[1] - y) <= 10. {
            at = [x, y];
        }
    }
    *NEXT.lock().unwrap_or_else(|e| e.into_inner()) = Some(Entry {
        name: name.into(),
        stop,
        at,
    });
}

fn floor(stop: Stop, at: [f32; 2]) -> f32 {
    if stop == PAD {
        stop.center([0.; 3], 0.)[2]
    } else {
        walkway::height(stop, at)
    }
}
fn next_stop(prev: Stop, at: [f32; 2]) -> Stop {
    if prev == PAD || car::portal(prev, at) {
        prev
    } else {
        walkway::nearest(at, prev)
    }
}

#[derive(Default)]
pub(in crate::shoprooms) struct Surface {
    pub(in crate::shoprooms) id: Entity,
    pub(in crate::shoprooms) mobile: Entity,
    pub(in crate::shoprooms) pad: Entity,
    pub(in crate::shoprooms) lift: Option<Entity>,
    pub(in crate::shoprooms) anchor: [f32; 2],
    pub(in crate::shoprooms) reserve_at: Option<[f32; 2]>,
    pub(in crate::shoprooms) z: f32,
    pub(in crate::shoprooms) name: Option<String>,
    pub(in crate::shoprooms) next_pos: u64,
    pub(in crate::shoprooms) next_ray: u64,
    pub(in crate::shoprooms) board: Option<[f32; 2]>,
    last: u64,
}

fn needs_swap(anchor: [f32; 2], at: [f32; 2]) -> bool {
    (anchor[0] - at[0]).abs() > 8.5 || (anchor[1] - at[1]).abs() > 3.7
}
impl Surface {
    // No waiting on WORLD while holding the rig. Never invent a step when
    // a script call is missed. Vertical travel belongs to the moving floor.
    pub(in crate::shoprooms) fn update(
        &mut self,
        boat: Entity,
        measured: [f32; 2],
        actor_z: f32,
        foot: bool,
        now: u64,
    ) -> Option<stretch::Walk> {
        let mut lock = WORLD.try_lock().ok()?;
        let w = &mut *lock;
        if w.boat != boat
            || w.mode != Mode::Deck
            || w.ashore
            || w.travel.is_some()
            || w.pilot.is_some()
            || w.put_at.is_some()
            || w.sail.is_some_and(|(_, skip)| skip)
        {
            return None;
        }
        let l = w.levels.as_mut()?;
        let spare = l.support()?;
        // Two spare floors, never the fixed helm anchor used by the crew.
        let main = l.plate(Stop::Lobby, [0; 2]);
        let pad = l.plate(PAD, [0; 2]);
        if [spare, main, pad].contains(&[0; 2])
            || !measured.iter().all(|x| x.is_finite())
            || !actor_z.is_finite()
        {
            return None;
        }
        let mut at = measured;
        let mut reset = false;
        if let Some(entry) = NEXT.lock().unwrap_or_else(|e| e.into_inner()).take() {
            if let Some(old) = self.name.take() {
                tracing::info!("native route: end {old} t {now}");
            }
            if entry.name != "finish" {
                self.name = Some(entry.name);
                at = entry.at;
                l.at = entry.stop;
                self.board = Some(at);
                self.next_pos = now;
                self.next_ray = now;
                reset = true;
            }
        }
        let first = w.walk.is_none() || self.id == [0; 2];
        if !reset {
            let expected = if first {
                floor(l.at, at)
            } else {
                self.z + PLATE_TOP
            };
            // A fresh transfer can still report the old passenger pose. Do
            // not pull a plate off the ship after an exit, swim or flight.
            if !foot || (actor_z - expected - 1.).abs() > if first { 0.60 } else { 1.8 } {
                return None;
            }
            if let Some(watch) = w.walk.as_ref().filter(|watch| watch.ride.moving()) {
                at = walkway::add(l.at.offset(), watch.at);
            } else if !walkway::surveyed(l.at, at, l.car_handle().is_some()) {
                return None;
            }
        }
        if reset || first {
            w.walk = Some(Watch {
                pace: Pace::default(),
                trace_back: false,
                trial: None,
                survey_start: now,
                path: 0,
                ride: car::Ride::Ready,
                lag: None,
                at: walkway::sub(at, l.at.offset()),
                last: now,
                input_frame: now,
                input_samples: 0,
                sample: ([0.; 3], now),
                next_log: now,
                trace: false,
                plate_z: floor(l.at, at) - PLATE_TOP,
            });
            self.reserve_at = None;
            self.mobile = main;
            self.pad = pad;
            self.id = if l.at == PAD { pad } else { main };
            self.anchor = if l.at == PAD { PAD.offset() } else { at };
            self.z = floor(l.at, at) - PLATE_TOP;
        }
        let watch = w.walk.as_mut()?;
        let dt = now.saturating_sub(self.last).min(40);
        self.last = now;
        let stop = l.at;
        let next = watch.ride.arrive(stop).unwrap_or_else(|| {
            if watch.ride.moving() {
                stop
            } else {
                next_stop(stop, at)
            }
        });
        if stop != next {
            l.handoff(next);
        }
        let cabin = l.car_handle();
        let level = (actor_z - self.z - PLATE_TOP - 1.).abs() < 0.32;
        let riding = cabin.is_some()
            && !reset
            && (watch.ride.moving() || level)
            && watch.ride.advance(next, at, dt);
        self.lift = cabin.filter(|_| riding || car::portal(next, at));
        let target = if riding {
            watch.ride.floor(next)
        } else {
            floor(next, at)
        };
        let z = target - PLATE_TOP;
        // The theatre aisle borders the upper surface, 3 m above it.
        // A sideways step must never catapult a passenger up a storey.
        if (z - self.z).abs() < 0.85 || riding || reset {
            self.z = z;
        }
        let delta = walkway::sub(at, self.anchor);
        // Stage the unoccupied floor parallel to the first one. Give it
        // the same hull motion before enabling contact. On the exchange
        // frame keep the outgoing floor moving through its final step.
        if self.id == pad || riding {
            self.reserve_at = None;
        } else if needs_swap(self.anchor, at) {
            self.id = if self.id == main { spare } else { main };
            let approach = self
                .reserve_at
                .filter(|&p| !needs_swap(p, at))
                .unwrap_or(at);
            self.reserve_at = Some(self.anchor);
            self.anchor = approach;
            tracing::info!("native route: handover t {now} at {at:.3?} deck {next:?}");
        } else if delta[0].abs() > 7.7 || delta[1].abs() > 3.15 {
            if self.reserve_at.is_none_or(|p| needs_swap(p, at)) {
                self.reserve_at = Some(at);
            }
        } else {
            self.reserve_at = None;
        }
        watch.at = walkway::sub(at, next.offset());
        watch.plate_z = self.z;
        watch.last = now;
        Some(stretch::Walk {
            offset: next.offset(),
            step: watch.at,
            z: self.z,
            enclosed: next.enclosed() || riding,
            support: Some(spare),
            rise: 0.,
            car: cabin.map(|e| (e, watch.ride.floor(next))),
            riding,
            followers: [[0; 2]; 4],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_overlap_before_either_rim() {
        assert!(!needs_swap([1., 1.], [9., 4.5]));
        for p in [[10., 1.], [-8., 1.], [1., 5.], [1., -3.]] {
            assert!(needs_swap([1., 1.], p));
            assert!(!needs_swap(p, p));
        }
    }
    #[test]
    fn rejects_off_ship_and_wrong_deck() {
        assert!(walkway::surveyed(PAD, PAD.offset(), false));
        assert!(!walkway::surveyed(PAD, [20., 11.], false));
        assert!(walkway::surveyed(Stop::Lobby, [-117.5, 2.25], true));
        assert!(!walkway::surveyed(Stop::Lobby, [120., 0.], true));
        assert!(!walkway::surveyed(Stop::Top, [f32::NAN, 0.], true));
    }
    #[test]
    fn isolated_pad_and_lower_stairs_use_their_own_levels() {
        let at = [113.4, 10.45];
        assert_eq!(next_stop(PAD, at), PAD);
        assert_eq!(floor(PAD, at), 18.32);
        assert_eq!(floor(Stop::Lobby, [-114., 1.125]), 9.53);
        assert_eq!(floor(Stop::Passage, [-110., 1.125]), 6.53);
        assert_eq!(next_stop(Stop::Lobby, [-109.8, 1.125]), Stop::Passage);
        assert_eq!(next_stop(Stop::Passage, [-111., 1.125]), Stop::Lobby);
    }
}
