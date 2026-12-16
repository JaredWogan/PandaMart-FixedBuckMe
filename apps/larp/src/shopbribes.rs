//! Bribes (owner, 2026-12-12: "Bribes you can pay to remove your wanted
//! level and also pay to have the cops ignore you for 5 minutes so you don't
//! get wanted"). Two rows on PandaMart's Bribes tab:
//! - Clear wanted level: the wanted level gone at once, $5,000 for one star,
//!   doubling a star. CLEAR_PLAYER_WANTED_LEVEL resets the ped's wanted
//!   state, the search included (CptnTrainer's clear: the native after the
//!   level set; shopphotos.rs uses it).
//! - Police look away: for 5 real minutes the wanted ceiling is 0, the police
//!   ignore the player and any level is cleared each tick; the old ceiling is
//!   put back exactly at the end. $25,000. Not while wanted. Not saved: a
//!   load ends it (the game starts its own wanted state afresh then).
//!
//! Neither is offered while the title shows its own mission objective (the
//! bodyguards' check, shophud.rs), so a mission's police are left alone.
//! Charges through shopmoney, exact.
//!
//! Test switches: `LARP_BRIBES_ASK=clear@w<s>|look@w<s>|...` asks as the
//! phone would; `LARP_BRIBES_WANTED=<stars>@w<s>` raises the wanted level (a
//! test of the clear); `LARP_BRIBES_MINUTES=<m>` shortens the look-away.

use crate::modaddr::Addr;
use crate::shopconfig::{self as cfg, K};
use crate::shopmoney::{Ask, money};
use crate::shopprompt::Source;
use larp_hle::settings::shop as menu;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::{call, place, read, token_of, u64_at, unplace, vehicles_near, with_program, Rooms, ENTITY_HANDLE, TASK_PIN, TASK_UNPIN};

/// GET_PLAYER_WANTED_LEVEL (ped 2) -> i32.
const GET_WANTED: Addr = Addr(0x3e8_85a0);
/// CLEAR_PLAYER_WANTED_LEVEL (ped 2).
const CLEAR_WANTED: Addr = Addr(0x3e8_3400);
/// SET_PLAYER_WANTED_LEVEL (ped 2, level): the test switch's raise.
const SET_WANTED: Addr = Addr(0x3e9_1db0);
/// SET_MAX_WANTED_LEVEL (int) and GET_MAX_WANTED_LEVEL ().
const SET_MAX_WANTED: Addr = Addr(0x3e9_0b70);
const GET_MAX_WANTED: Addr = Addr(0x3e8_6760);
/// SET_POLICE_IGNORE_PLAYER (ped 2, bool) (vise: toggles CWanted+0x10 bit 11).
const POLICE_IGNORE: Addr = Addr(0x3e9_0ff0);
/// GET_INVENTORY_ID_FROM_PED (ped 2): the money's inventory.
const INVENTORY_ID_FROM_PED: Addr = Addr(0x3e8_a2d0);

/// The rows' keys ("BR").
pub(crate) const CLEAR: u32 = 0x4252_0001;
pub(crate) const LOOK: u32 = 0x4252_0002;
pub(crate) const ROAD: u32 = 0x4252_0003;
/// The time to get away after a paid clear (the lead, 2026-12-12 19:40).
/// (shopconfig's `clear_wanted_grace_seconds`.)
fn grace_secs() -> u64 {
    cfg::int(K::CLEAR_GRACE_SECONDS) as u64
}

/// MAP::IS_WAYPOINT_ACTIVE () and _GET_WAYPOINT_COORDS () -> a vector (two
/// cells), as CptnTrainer's "teleport to waypoint" reads them (vise's table).
const IS_WAYPOINT: Addr = Addr(0x44c_0de0);
const WAYPOINT_COORDS: Addr = Addr(0x44b_e440);
/// HUD::_SET_NEW_WAYPOINT_AT_COORD (x, y, z, i32): the test switch's marker.
const SET_WAYPOINT: Addr = Addr(0x44c_3730);
/// The vehicle density multipliers for this frame (f32).
const VEHICLE_DENSITY: Addr = Addr(0x4a9_2990);
const RANDOM_VEHICLE_DENSITY: Addr = Addr(0x4a9_0fd0);
/// Entities: coordinates, the driver's seat, mission entity, deletes.
const GET_COORDS: Addr = Addr(0x3c0_9d00);
const PED_IN_SEAT: Addr = Addr(0x4a8_5110);
const IS_MISSION_ENTITY: Addr = Addr(0x3c0_d820);
const SET_MISSION_ENTITY: Addr = Addr(0x3c1_2f00);
const DELETE_VEHICLE: Addr = Addr(0x4a8_0530);
const DELETE_PED: Addr = Addr(0x4bc_9280);
/// PATH (vise's table): the GPS route's points (slot) and point (slot,
/// out vector, index); the closest road node with its heading (vector, out
/// vector, out heading, node type); a node's properties (vector, out density,
/// out flags). For the side roads of Clear the road (part b, not built yet).
const ROUTE_POINTS: Addr = Addr(0x3c0_c0f0);
const ROUTE_POINT: Addr = Addr(0x3c0_c090);
const CLOSEST_NODE_HEADING: Addr = Addr(0x445_dbe0);
const NODE_PROPERTIES: Addr = Addr(0x445_f610);

/// Part b: police cars across the side roads: "lowline" (0xe72c86983fef4c16),
/// the model of the patrol cars _IS_LAW_ENFORCEMENT_VEHICLE names (run 782),
/// made plain (run 783): its police look is a vehicle preset. Each made car's
/// possible presets are read (_GET_POSSIBLE_PRESETS_FOR_VEHICLE, 0x4a85620:
/// the vehicle and a slot the title fills with a managed array, its count at
/// +0x8, its element size at +0x10, its u32 hashes from +0x28) and applied in
/// turn (_APPLY_VEHICLE_PRESET_BY_HASH, 0x4a7e950) until the game calls the
/// car law enforcement; that preset is kept for the session. (Run 777:
/// "stanierg2" is a civilian sedan.)
const LOWLINE: u64 = 0xe72c_8698_3fef_4c16;
/// What is placed now: "riot" (Brute Police Riot, 0x0BB9FDEFC4BDE3DB), a police
/// model with its own police look (run 787: none of the lowline's four presets
/// sets the law flag, and the made lowlines look plain).
const RIOT: u64 = 0x0bb9_fdef_c4bd_e3db;
const GET_PRESETS: Addr = Addr(0x4a8_5620);
const APPLY_PRESET: Addr = Addr(0x4a7_e950);
/// The police preset: 0 not looked for yet, u32::MAX none found.
static POLICE_PRESET: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// The lowline's possible presets and the next to give (run 787: four,
/// none sets the law flag; the cars get them in turn, to see the look).
static PRESETS: Mutex<(Vec<u32>, usize)> = Mutex::new((Vec::new(), 0));
/// _IS_LAW_ENFORCEMENT_VEHICLE (vehicle 2) [0x1A222320871FDED3, CptnTrainer's].
const IS_LAW_VEHICLE: Addr = Addr(0x4a8_9010);
/// The officers by the vehicles (vise 64e08a1 leads): s_m_x_pg_policeambient_00,
/// armed with lo_police_officer, standing with "stand_police_guard"; made as the
/// house staff are (VI_CREATE_PED_FROM_MODEL_ASYNC, shopstaff.rs cells).
const OFFICER: u64 = 0x9a48_388b_0ad1_e29f;
/// The patrol car's look as mod items (vise 64e08a1, tested in game there):
/// GET_MOD_ITEMS_ON_VEHICLE (vehicle, out slot: a managed array, count +0x8,
/// size +0x10, the item hashes' low 4 bytes from +0x28), ADD_MOD_ITEM_TO_VEHICLE
/// (vehicle, item, false), REMOVE_MOD_ITEM_FROM_VEHICLE (vehicle, item). An
/// ambient police lowline's items are read once a session and given to ours.
const GET_MOD_ITEMS: Addr = Addr(0x4a8_44f0);
const ADD_MOD_ITEM: Addr = Addr(0x4a7_e390);
const REMOVE_MOD_ITEM: Addr = Addr(0x4a8_cf40);
static POLICE_ITEMS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
/// _GET_PREDEFINED_VEHICLE_HASH (vehicle, bool) -> i32 and _GET_ALL_VEHICLE_TAGS
/// (vehicle, out u64) [vise leads]; the variations our lowlines are made with
/// in turn (create cell 3's low half; run 855: the police lowline's mod items
/// read as none).
const PREDEFINED_HASH: Addr = Addr(0x4a8_5680);
const ALL_TAGS: Addr = Addr(0x4a8_1be0);
static VARIATIONS: Mutex<(Vec<u32>, usize)> = Mutex::new((Vec::new(), 0));
/// The law vehicle models seen this session (road cars only), for
/// LARP_BRIBES_ROAD_MODEL=law: the spots get them in turn (the lead: a
/// dedicated police model may spawn with its paint and bar).
static LAW_MODELS: Mutex<Vec<u64>> = Mutex::new(Vec::new());
static LAW_TURN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// _SET_VEHICLE_SPECIAL_LIGHTS (vehicle, on) and _SET_EMERGENCY_VEHICLE_SIREN_STATE
/// (vehicle, state 0-5, sub mode 0-2, i32) [vise leads]: the light bar on.
const SPECIAL_LIGHTS: Addr = Addr(0x4a9_4780);
const EMERGENCY_SIREN_STATE: Addr = Addr(0x4a8_f360);
/// AUDIO::SET_SIREN_WITH_NO_DRIVER (vehicle, on) [vise]: run 861's vans showed
/// no light at dusk; an empty vehicle may need it for its lights.
const SIREN_NO_DRIVER: Addr = Addr(0x4bf_9430);
const OFFICER_LOADOUT: u32 = 0xadbc_0c67;
const OFFICER_STANCE: u32 = 0x7973_21eb;
const PED_TASK: u64 = 0x50c4_00f3_3d4a_0d55;
const CREATE_PED: Addr = Addr(0x4bc_8dc0);
const BLOCK_EVENTS: Addr = Addr(0x4bd_5cb0);
const KEEP_TASK: Addr = Addr(0x4bd_95e0);
const SCENARIO_IN_PLACE: Addr = Addr(0x44c_85f0);
const SET_REL: Addr = Addr(0x4bd_a5d0);
const REL_PLAYER_ALLY: u32 = 0xa448_ef1c;
/// _0xCC532654BF7AE433 (CptnTrainer's IS_PED_A_COP; ped 2) -> bool.
const IS_PED_A_COP: Addr = Addr(0x3e8_c080);
const MAX_BLOCKS: usize = 8;
/// VI_CREATE_VEHICLE_ASYNC as the cruise ship's boat is made (shopcruise.rs).
const CREATE_VEHICLE: Addr = Addr(0x4a8_0260);
const VEHICLE_TASK: u64 = 0xb160_382e_3f59_ff92;
const DOES_EXIST: Addr = Addr(0x3c0_7510);
const FREEZE: Addr = Addr(0x3c0_8a00);
const ON_GROUND: Addr = Addr(0x4a9_4020);
/// SET_VEHICLE_SIREN (vehicle, on), SET_VEHICLE_HAS_MUTED_SIRENS (vehicle,
/// on): the lights without the sound; SET_VEHICLE_ENGINE_ON, _DOORS_LOCKED.
const SIREN: Addr = Addr(0x4a9_4660);
const MUTED_SIRENS: Addr = Addr(0x4a9_3600);
const ENGINE_ON: Addr = Addr(0x4a9_3160);
const DOORS_LOCKED: Addr = Addr(0x4a9_2fe0);
/// GET_VEHICLE_CLASS_FROM_NAME (model): logged once (18: emergency).
const CLASS_FROM_NAME: Addr = Addr(0x4a8_6280);

/// The cars across the side roads: where they go (place, heading), those
/// made, the one being made, the next spot, and whether the road is kept.
struct Blocks {
    model: u64,
    /// Each car's place and heading, and its officer's place and heading.
    spots: Vec<([f32; 3], f32, [f32; 4])>,
    cars: Vec<[u64; 2]>,
    task: Option<(usize, [u64; 4], u64)>,
    next: usize,
    officers: Vec<[u64; 2]>,
    otask: Option<(usize, [u64; 4], u64)>,
    onext: usize,
    /// The game's own patrol cars near him when the road was bought, moved
    /// onto the nearest spots (their police look is real); riot vans for the
    /// rest.
    borrowed: Vec<[u64; 2]>,
    active: bool,
}

static BLOCKS: Mutex<Blocks> = Mutex::new(Blocks { model: 0, spots: Vec::new(), cars: Vec::new(), task: None, next: 0, officers: Vec::new(), otask: None, onext: 0, borrowed: Vec::new(), active: false });

pub(super) fn is_mod_actor(ped: [u64; 2]) -> bool {
    super::staff::protected_by(&BLOCKS, |blocks| blocks.officers.contains(&ped))
}

fn f(v: f32) -> u64 {
    u64::from(v.to_bits())
}
/// The test switch's weapon for a real offence: _GIVE_WEAPON_COLLECTION_TO_PED
/// (ped 2, loadout, stage), GET_BEST_PED_WEAPON, SET_CURRENT_PED_WEAPON (as the
/// bodyguards are armed, shopguards.rs).
const GIVE_LOADOUT: Addr = Addr(0x4a8_7ea0);
const BEST_WEAPON: Addr = Addr(0x4a8_21a0);
const SET_WEAPON: Addr = Addr(0x4a8_eca0);
const LOADOUT_STAGE: u32 = 0x0665_32dd;
/// LAW::GET_WANTED_SCORE (ped 2) -> i32: the wanted state's score (+0x5f28,
/// beside the level at +0x5f2c; the title's own read). Logged with the level:
/// runs 767 and 776 showed a red star and a red map after a clear while the
/// level read 0.
const GET_WANTED_SCORE: Addr = Addr(0x3e8_8620);
/// LAW::_GET_WANTED_INCIDENT_FOR_PED (ped 2, i32, bool) -> incident id, and
/// LAW::_DISCARD_CRIMES_OF_PED (ped 2) [vise: estimate low]: the red star and
/// red map that stay after a clear (runs 767, 776) may be an open incident;
/// LARP_BRIBES_DISCARD=1 discards his crimes after a paid clear (a test).
const INCIDENT_FOR_PED: Addr = Addr(0x3e8_8160);
/// The test switch's patrol car theft (LARP_BRIBES_STEAL): the entity's
/// heading, speed and place.
const GET_HEADING: Addr = Addr(0x3c0_9ed0);
const SET_HEADING: Addr = Addr(0x3c1_3b80);
const SPEED: Addr = Addr(0x3c0_a900);
const SET_COORDS: Addr = Addr(0x3c1_3760);
const DISCARD_CRIMES: Addr = Addr(0x3e8_3c20);
/// vise's "wipe all heat and ID" order (design\VISE-UPDATE-2026-12-12.md 2, lead
/// 5), done at every paid clear: LAW::_CLEAR_CRIME_RECORD_FOR_PED (ped, true),
/// _ABSOLVE_PED_CRIMES (ped, 0, handle 0), _ABSOLVE_PED_FROM_WITNESSES (ped,
/// 0, true), _ABSOLVE_PED_RECOGNITION (ped, 0, handle 0), then
/// _END_LAW_RESPONSE_FOR_PED (ped): the owner's play, a level back 1.5 s after
/// a paid clear during a guard fight.
const CLEAR_RECORD: Addr = Addr(0x3e8_2fa0);
const ABSOLVE_CRIMES: Addr = Addr(0x3c0_40e0);
const ABSOLVE_WITNESSES: Addr = Addr(0x3c0_4150);
const ABSOLVE_RECOGNITION: Addr = Addr(0x3c0_41b0);
const END_LAW_RESPONSE: Addr = Addr(0x3e8_24f0);
/// LAW::_SET_WANTED_ACTION_IGNORED_FOR_PED (ped, b): his actions bring no
/// stars; on while a clear's time to get away, the look-away or the road
/// holds (vise sets it each tick on the player).
const ACTION_IGNORED: Addr = Addr(0x3e9_1860);
/// Whether ACTION_IGNORED is on now (set off once when nothing holds).
static IGNORED_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The cruise ship's owner is on the moored ship's decks (shopcruise.rs sets
/// it each tick). The game gives one star for standing on parts of that ship
/// (the pool deck, run 1032; the stairs deck's end, 840); he owns her, so a
/// star that began aboard while he was not wanted is cleared. A level he
/// brought aboard is left alone. (Run 1034 held the game's ignored-action
/// native there: a level of 2 brought aboard was gone 2 s later; taken out.)
static SHIP_HOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// His wanted level when the hold began (-1 while it is off).
static SHIP_START: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

/// shopcruise.rs: he owns the cruise ship and is below decks (true), or not.
pub(crate) fn ship_hold(on: bool) {
    SHIP_HOLD.store(on, std::sync::atomic::Ordering::Relaxed);
}
/// LO_MISSION_DEFAULT_PISTOL.
const PISTOL_LOADOUT: u32 = 0x8db3_5c42;
const IN_ANY_VEHICLE: Addr = Addr(0x4bf_5e90);
const VEHICLE_USING: Addr = Addr(0x4bf_5050);

/// Clearing the road to a marker `metres` away: $5,000 and $10 a metre,
/// to the nearest $500, at most $60,000 (the lead's figures; shopconfig's).
pub(crate) fn road_price(metres: f32) -> u32 {
    let raw = cfg::get(K::ROAD_BASE) as f32 + cfg::get(K::ROAD_PER_METRE) as f32 * metres.max(0.0);
    let step = cfg::get(K::ROAD_ROUND) as f32;
    (((raw / step).round() * step) as u32).min(cfg::money(K::ROAD_MOST))
}

/// The marker must be at least this far (shopconfig's), and the line saying so.
fn road_min() -> f32 {
    cfg::get(K::ROAD_MIN_METRES) as f32
}
fn too_close() -> String {
    format!("Your marker is too close. Set it at least {} m away.", cfg::int(K::ROAD_MIN_METRES))
}

/// "1.2 km" or "640 m".
fn distance_text(metres: f32) -> String {
    if metres >= 1000.0 { format!("{:.1} km", metres / 1000.0) } else { format!("{:.0} m", metres) }
}
/// The look-away's price and length (shopconfig's).
pub(crate) fn look_price() -> u32 {
    cfg::money(K::LOOK_PRICE)
}
fn look_minutes_set() -> u64 {
    cfg::int(K::LOOK_MINUTES) as u64
}

/// Clearing `stars`: $5,000 for one, doubling a star (shopconfig's first
/// star and step).
pub(crate) fn clear_price(stars: i32) -> u32 {
    let step = cfg::get(K::CLEAR_STEP_PERCENT) / 100.0;
    if stars <= 0 { 0 } else { (cfg::get(K::CLEAR_FIRST_STAR) * step.powi(stars.min(6) - 1)).round().min(1e9) as u32 }
}

/// "double", "the same", "three times as much", "50 % more": each star
/// more against the one before.
fn step_text() -> String {
    match cfg::int(K::CLEAR_STEP_PERCENT) {
        100 => "the same".into(),
        200 => "double".into(),
        s if s % 100 == 0 => format!("{} times as much", cfg::word(s / 100)),
        s => format!("{} % more", s - 100),
    }
}

pub(crate) fn is_ours(key: u32) -> bool {
    key == CLEAR || key == LOOK || key == ROAD
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Job {
    Clear { stars: i32, price: u32 },
    Look,
    Road { price: u32 },
}

#[path = "shopairport.rs"]
mod airport;

struct State {
    airport: airport::Pass,
    started: Instant,
    /// The wanted level and the title's objective, as last read.
    stars: i32,
    objective: bool,
    asked: Option<u32>,
    job: Option<(u64, Job)>,
    /// The look-away: when it ends, and the ceiling to put back.
    look: Option<(Instant, i32)>,
    lines: Vec<String>,
    line: Option<(String, Instant)>,
    asks: Vec<(String, u64, bool)>,
    raises: Vec<(i32, u64, bool)>,
    hook_at: u64,
    /// After a paid clear, GRACE_SECS to get away: until then the ceiling is
    /// 0, the police ignore him and a level coming back is cleared (run 767:
    /// a forced level came back 10 s on; the owner's play 19:23: during his
    /// guards' fight 2 stars came back 1.5 s after a paid clear, then 3).
    /// The ceiling to put back (-1: the look-away's or the road's to keep).
    grace: Option<(Instant, i32)>,
    /// The map marker and its flat distance, as last read.
    waypoint: Option<[f32; 3]>,
    distance: f32,
    /// The road kept clear: until, to where, the ceiling to put back, the
    /// vehicles taken away, the next sweep.
    road: Option<(Instant, [f32; 3], i32)>,
    removed: u32,
    sweep_at: Instant,
    marks: Vec<(String, u64, bool)>,
    probes: Vec<(String, u64, bool)>,
    arms: Vec<(String, u64, bool)>,
    score: i32,
    incident: i32,
    steals: Vec<(String, u64, bool)>,
    steal_next: u64,
}

impl State {
    fn new() -> Self {
        let parse = |name: &str| -> Vec<(String, u64)> {
            super::switch(name).map_or_else(Vec::new, |v| {
                v.split('|').filter_map(|p| p.split_once('@').and_then(|(a, t)| Some((a.trim().to_owned(), (t.trim().trim_start_matches('w').parse::<f64>().ok()? * 1000.0) as u64)))).collect()
            })
        };
        State {
            airport: airport::Pass::default(),
            started: Instant::now(),
            stars: 0,
            objective: false,
            asked: None,
            job: None,
            look: None,
            lines: Vec::new(),
            line: None,
            asks: parse("LARP_BRIBES_ASK").into_iter().map(|(a, t)| (a, t, false)).collect(),
            raises: parse("LARP_BRIBES_WANTED").into_iter().filter_map(|(a, t)| Some((a.parse().ok()?, t, false))).collect(),
            hook_at: 0,
            grace: None,
            waypoint: None,
            distance: 0.0,
            road: None,
            removed: 0,
            sweep_at: Instant::now(),
            marks: parse("LARP_BRIBES_WAYPOINT").into_iter().map(|(a, t)| (a, t, false)).collect(),
            probes: parse("LARP_BRIBES_PROBE").into_iter().map(|(a, t)| (a, t, false)).collect(),
            arms: parse("LARP_BRIBES_ARM").into_iter().map(|(a, t)| (a, t, false)).collect(),
            score: 0,
            incident: 0,
            steals: parse("LARP_BRIBES_STEAL").into_iter().map(|(a, t)| (a, t, false)).collect(),
            steal_next: 0,
        }
    }
    fn ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }
    fn say(&mut self, line: String) {
        tracing::info!("bribes: line: {line}");
        menu::status(line.clone());
        self.lines.push(line);
    }
    fn look_minutes() -> u64 {
        super::switch("LARP_BRIBES_MINUTES").and_then(|v| v.trim().parse().ok()).unwrap_or_else(look_minutes_set)
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// The rows for the catalogue.
pub(crate) fn rows() -> Vec<menu::Entry> {
    vec![
        menu::Entry { key: CLEAR, name: "  Clear wanted level".to_owned() },
        menu::Entry { key: LOOK, name: "  Police look away".to_owned() },
        menu::Entry { key: ROAD, name: "  Clear the road".to_owned() },
    ]
}

/// The phone's name and text for row `key`.
pub(crate) fn detail(key: u32) -> Option<(String, String)> {
    match key {
        CLEAR => Some(("Clear wanted level".to_owned(), format!("Your wanted level is withdrawn, and the police leave you alone for {}. The fee is {} for one star, {} for each star more.", cfg::count(grace_secs() as i64, "second", "seconds"), money(i64::from(clear_price(1))), step_text()))),
        LOOK => Some(("Police look away".to_owned(), format!("For {} the police are otherwise engaged: they ignore you and you cannot become wanted. Not available while you are wanted.", cfg::count(look_minutes_set() as i64, "minute", "minutes")))),
        ROAD => Some(("Clear the road".to_owned(), format!("Traffic is kept off the road to your map marker, and the police ignore you until you arrive. The fee is {} plus {} a metre, at most {}.", money(cfg::int(K::ROAD_BASE)), money(cfg::int(K::ROAD_PER_METRE)), money(cfg::int(K::ROAD_MOST))))),
        _ => None,
    }
}

/// The rows' live state: the price for the stars now, the time left.
pub(crate) fn live() -> Vec<(u32, menu::Live)> {
    let Ok(g) = STATE.try_lock() else { return Vec::new() };
    let Some(s) = g.as_ref() else {
        return vec![(CLEAR, menu::Live { button: Some("Clear wanted level".into()), disabled: true, tag: Some("Loading".into()), ..Default::default() })];
    };
    // A row that cannot be bought now: its button disabled with a short tag
    // and the reason as a line (the phone shows a disabled button only with
    // a tag: run 767's "You are not wanted." did not show).
    let off = |button: &str, tag: &str, why: &str, price: Option<u32>| menu::Live {
        button: Some(button.into()),
        tag: Some(tag.into()),
        disabled: true,
        lines: vec![why.to_owned()],
        price: price.map(|p| money(i64::from(p))),
        ..Default::default()
    };
    let stars_line = |n: i32| if n <= 0 { "Wanted level: none.".to_owned() } else { format!("Wanted level: {n} {}.", if n == 1 { "star" } else { "stars" }) };
    let clear = if s.stars <= 0 {
        off("Clear wanted level", "Not wanted", "You are not wanted.", Some(clear_price(1)))
    } else if s.objective {
        off("Clear wanted level", "Not now", "Not during a mission.", Some(clear_price(s.stars)))
    } else {
        let p = clear_price(s.stars);
        menu::Live { button: Some(format!("Pay {}", money(i64::from(p)))), price: Some(money(i64::from(p))), lines: vec![stars_line(s.stars)], ..Default::default() }
    };
    let look = match s.look {
        Some((end, _)) => {
            let left = end.saturating_duration_since(Instant::now()).as_secs();
            menu::Live { button: Some("Police look away".into()), price: Some(money(i64::from(look_price()))), disabled: true, tag: Some("Active".into()), lines: vec![format!("Time left: {}:{:02}.", left / 60, left % 60)], ..Default::default() }
        }
        None if s.stars > 0 => off("Police look away", "Wanted", "Clear your wanted level first.", Some(look_price())),
        None if s.road.is_some() => off("Police look away", "Not now", "The road is already clear: the police ignore you.", Some(look_price())),
        None if s.objective => off("Police look away", "Not now", "Not during a mission.", Some(look_price())),
        None => menu::Live { button: Some(format!("Pay {}", money(i64::from(look_price())))), price: Some(money(i64::from(look_price()))), ..Default::default() },
    };
    let price = road_price(s.distance);
    let to_marker = format!("To your marker: {}.", distance_text(s.distance));
    let road = match (s.road, s.waypoint) {
        (Some((end, _, _)), _) => {
            let left = end.saturating_duration_since(Instant::now()).as_secs();
            menu::Live { button: Some("Clear the road".into()), disabled: true, tag: Some("Active".into()), lines: vec![format!("Time left: {}:{:02}.", left / 60, left % 60), to_marker], ..Default::default() }
        }
        (None, None) => off("Clear the road", "No marker", "Set a waypoint on the map first.", None),
        (None, Some(_)) if s.distance < road_min() => off("Clear the road", "Too close", &too_close(), None),
        (None, Some(_)) if s.stars > 0 => off("Clear the road", "Wanted", "Clear your wanted level first.", Some(price)),
        (None, Some(_)) if s.look.is_some() => off("Clear the road", "Not now", "The police are already looking away.", Some(price)),
        (None, Some(_)) if s.objective => off("Clear the road", "Not now", "Not during a mission.", Some(price)),
        (None, Some(_)) => menu::Live { button: Some(format!("Pay {}", money(i64::from(price)))), price: Some(money(i64::from(price))), lines: vec![to_marker], ..Default::default() },
    };
    vec![(CLEAR, clear), (LOOK, look), (ROAD, road)]
}

/// A row's button pressed (the phone): handled on the next tick.
pub(crate) fn ask(key: u32) {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let s = g.get_or_insert_with(State::new);
    if !crate::modsave::ready() {
        menu::status("Nothing done. Wait until the game has loaded.");
        return;
    }
    s.asked = Some(key);
}

/// On the shop's hook (the title's script thread, inside a native call):
/// the wanted level read, asks and charges settled, the look-away kept and
/// ended, its lines shown.
pub(crate) fn tick(image: usize, original: usize) {
    if image == 0 || original == 0 {
        return;
    }
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = g.get_or_insert_with(State::new);
    let now = s.ms();
    if now < s.hook_at {
        return;
    }
    // (While the road is kept, every call: the density multipliers hold for a frame.)
    s.hook_at = now + if s.job.is_some() || s.road.is_some() { 1 } else { 100 };
    if s.line.as_ref().is_some_and(|l| l.1.elapsed() >= Duration::from_secs(6)) {
        s.line = None;
    }
    if s.line.is_none() && !s.lines.is_empty() {
        s.line = Some((s.lines.remove(0), Instant::now()));
    }
    crate::shopprompt::offer(Source::Bribes, s.line.as_ref().map(|l| (0.0, l.0.clone())));
    if !crate::modsave::ready() || menu::world_ms().is_none() {
        return;
    }
    // SAFETY: on the hook's script thread inside a native call, throughout.
    unsafe {
        let me = call(original, &[]);
        if me[0] == 0 && me[1] == 0 {
            return;
        }
        let stars = call(image + GET_WANTED, &[me[0], me[1]])[0] as u32 as i32;
        let score = call(image + GET_WANTED_SCORE, &[me[0], me[1]])[0] as u32 as i32;
        let incident = call(image + INCIDENT_FOR_PED, &[me[0], me[1], 0, 0])[0] as u32 as i32;
        if stars != s.stars || score != s.score || incident != s.incident {
            tracing::info!("bribes: wanted level {} -> {stars}, score {} -> {score}, incident {} -> {incident}{}", s.stars, s.score, s.incident, if s.look.is_some() { " (the police look away)" } else if s.road.is_some() { " (the road is clear)" } else { "" });
        }
        s.score = score;
        s.incident = incident;
        s.stars = stars;
        s.objective = crate::shophud::title_objective_shows(image);
        // The map marker and its distance.
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        s.airport.update(image, [me[0], me[1]], pos, stars, score, incident, s.objective);
        s.waypoint = if call(image + IS_WAYPOINT, &[])[0] & 0xff != 0 {
            let w = call(image + WAYPOINT_COORDS, &[]);
            let to = [w[0] as u32, (w[0] >> 32) as u32, w[1] as u32].map(f32::from_bits);
            to.iter().all(|c| c.is_finite() && c.abs() < 1.0e6).then_some(to)
        } else {
            None
        };
        s.distance = s.waypoint.map_or(0.0, |w| ((w[0] - pos[0]).powi(2) + (w[1] - pos[1]).powi(2)).sqrt());
        if let Some(n) = s.marks.iter().position(|m| !m.2 && crate::shopgoto::due(m.1, now)) {
            s.marks[n].2 = true;
            let v: Vec<f32> = s.marks[n].0.split(',').filter_map(|t| t.trim().parse().ok()).collect();
            if v.len() >= 2 {
                let f = |x: f32| u64::from(x.to_bits());
                call(image + SET_WAYPOINT, &[f(v[0]), f(v[1]), f(v.get(2).copied().unwrap_or(0.0)), 0]);
                tracing::info!("bribes test: a waypoint asked at ({:.1} {:.1}); active {}", v[0], v[1], call(image + IS_WAYPOINT, &[])[0] & 0xff != 0);
            }
        }
        // LARP_BRIBES_ARM=pistol@w<s>: the player given a pistol, drawn (a
        // test's real offence: shots near the police).
        if let Some(n) = s.arms.iter().position(|m| !m.2 && crate::shopgoto::due(m.1, now)) {
            s.arms[n].2 = true;
            call(image + GIVE_LOADOUT, &[me[0], me[1], u64::from(PISTOL_LOADOUT), u64::from(LOADOUT_STAGE)]);
            let best = call(image + BEST_WEAPON, &[me[0], me[1], 0, 1])[0] as u32;
            call(image + SET_WEAPON, &[me[0], me[1], u64::from(best), 1, 0, 0, 0, 4]);
            tracing::info!("bribes test: the player given a pistol (best weapon {best:08x}) and it drawn");
        }
        // LARP_BRIBES_STEAL=car@w<s>: he is put at the driver's door of the
        // nearest law vehicle standing still, facing it; the run's input
        // presses Y (a patrol car taken: a crime the police cannot miss).
        // (Run 785: the one law vehicle near was driving: looked for every 2 s
        // for a minute; then Y pressed through the live input file.)
        if now >= s.steal_next {
            if let Some(n) = s.steals.iter().position(|m| !m.2 && crate::shopgoto::due(m.1, now)) {
                let done = to_patrol_car(image, [me[0], me[1]], pos);
                if done || now > s.steals[n].1.saturating_add(60_000) {
                    s.steals[n].2 = true;
                } else {
                    s.steal_next = now + 2000;
                }
            }
        }
        // LARP_BRIBES_PROBE=route@w<s>: the GPS route, its side roads, the
        // vehicles near (part b's reading).
        if let Some(n) = s.probes.iter().position(|m| !m.2 && crate::shopgoto::due(m.1, now)) {
            s.probes[n].2 = true;
            probe(image, pos, s.waypoint);
        }
        // The road: kept, or ended.
        if let Some((end, to, ceiling)) = s.road {
            let arrived = ((to[0] - pos[0]).powi(2) + (to[1] - pos[1]).powi(2)).sqrt() < 40.0;
            let gone = s.waypoint.is_none();
            if arrived || gone || Instant::now() >= end {
                call(image + POLICE_IGNORE, &[me[0], me[1], 0]);
                call(image + SET_MAX_WANTED, &[ceiling as u32 as u64]);
                s.road = None;
                BLOCKS.lock().unwrap_or_else(|e| e.into_inner()).active = false;
                tracing::info!("bribes: the road open again ({}); {} vehicles taken away; the wanted ceiling back to {ceiling}", if arrived { "arrived" } else if gone { "the marker removed" } else { "time" }, s.removed);
                s.say("The road is open again.".to_owned());
            } else {
                let zero = u64::from(0f32.to_bits());
                call(image + VEHICLE_DENSITY, &[zero]);
                call(image + RANDOM_VEHICLE_DENSITY, &[zero]);
                call(image + SET_MAX_WANTED, &[0]);
                call(image + POLICE_IGNORE, &[me[0], me[1], 1]);
                if s.stars > 0 {
                    clear(image, [me[0], me[1]]);
                    s.stars = 0;
                }
                if Instant::now() >= s.sweep_at {
                    s.sweep_at = Instant::now() + Duration::from_millis(500);
                    s.removed += sweep(image, [me[0], me[1]], pos, to);
                }
            }
        }
        // Test switches.
        if let Some(n) = s.raises.iter().position(|r| !r.2 && crate::shopgoto::due(r.1, now)) {
            s.raises[n].2 = true;
            let stars = s.raises[n].0;
            call(image + SET_WANTED, &[me[0], me[1], stars as u32 as u64]);
            tracing::info!("bribes test: wanted level {} -> {} (asked {stars})", s.stars, call(image + GET_WANTED, &[me[0], me[1]])[0] as u32 as i32);
        }
        // ("clear+": asked once he is wanted, up to 90 s on; run 774: the
        // police's own star came 24 s after the shots, when they arrived.)
        let stars_now = s.stars;
        if let Some(n) = s.asks.iter().position(|a| !a.2 && crate::shopgoto::due(a.1, now) && !(a.0.ends_with('+') && stars_now <= 0 && now < a.1.saturating_add(90_000))) {
            s.asks[n].2 = true;
            // (Run 771: "road" was taken for the look-away.)
            let key = match s.asks[n].0.trim_end_matches('+') {
                "clear" => CLEAR,
                "road" => ROAD,
                _ => LOOK,
            };
            tracing::info!("bribes test: {} asked as the phone would", s.asks[n].0);
            menu::ask(key);
        }
        // The clear's time to get away: kept every tick, ended on time.
        if let Some((end, ceiling)) = s.grace {
            let other = s.look.is_some() || s.road.is_some();
            if Instant::now() >= end {
                s.grace = None;
                if ceiling >= 0 && !other {
                    call(image + SET_MAX_WANTED, &[ceiling as u32 as u64]);
                    call(image + POLICE_IGNORE, &[me[0], me[1], 0]);
                    tracing::info!("bribes: the clear's {} s to get away over; the wanted ceiling back to {ceiling} (reads {})", grace_secs(), call(image + GET_MAX_WANTED, &[])[0] as u32 as i32);
                }
            } else {
                if !other {
                    call(image + SET_MAX_WANTED, &[0]);
                    call(image + POLICE_IGNORE, &[me[0], me[1], 1]);
                }
                if s.stars > 0 {
                    clear(image, [me[0], me[1]]);
                    tracing::info!("bribes: a wanted level of {} back after the clear: cleared again", s.stars);
                    s.stars = 0;
                }
            }
        }
        // On his own cruise ship's decks: a star that began aboard while he
        // was not wanted is cleared (the game's off-limits parts); a level he
        // brought stays.
        let ship = SHIP_HOLD.load(std::sync::atomic::Ordering::Relaxed);
        let start = SHIP_START.load(std::sync::atomic::Ordering::Relaxed);
        if ship && start < 0 {
            SHIP_START.store(s.stars, std::sync::atomic::Ordering::Relaxed);
            tracing::info!("bribes: on his cruise ship's decks (wanted level {})", s.stars);
        } else if ship && start == 0 && s.stars > 0 {
            clear(image, [me[0], me[1]]);
            tracing::info!("bribes: a wanted level of {} that began on his cruise ship's decks cleared (score {})", s.stars, s.score);
            s.stars = 0;
        } else if !ship && start >= 0 {
            SHIP_START.store(-1, std::sync::atomic::Ordering::Relaxed);
            tracing::info!("bribes: off his cruise ship's decks (wanted level {})", s.stars);
        }
        // His actions bring no stars while the clear's time, the look-away or
        // the road holds.
        let hold = s.grace.is_some() || s.look.is_some() || s.road.is_some();
        if hold {
            call(image + ACTION_IGNORED, &[me[0], me[1], 1]);
            IGNORED_ON.store(true, std::sync::atomic::Ordering::Relaxed);
        } else if IGNORED_ON.swap(false, std::sync::atomic::Ordering::Relaxed) {
            call(image + ACTION_IGNORED, &[me[0], me[1], 0]);
            tracing::info!("bribes: his actions count again");
        }
        // The look-away: kept every tick, ended on time.
        if let Some((end, ceiling)) = s.look {
            if Instant::now() >= end {
                call(image + POLICE_IGNORE, &[me[0], me[1], 0]);
                call(image + SET_MAX_WANTED, &[ceiling as u32 as u64]);
                s.look = None;
                tracing::info!("bribes: the look-away ended; the wanted ceiling back to {ceiling} (reads {})", call(image + GET_MAX_WANTED, &[])[0] as u32 as i32);
                s.say("The police are watching again.".to_owned());
            } else {
                call(image + SET_MAX_WANTED, &[0]);
                call(image + POLICE_IGNORE, &[me[0], me[1], 1]);
                if s.stars > 0 {
                    clear(image, [me[0], me[1]]);
                    tracing::info!("bribes: a wanted level of {} cleared during the look-away", s.stars);
                    s.stars = 0;
                }
            }
        }
        // A charge settled.
        if let Some((ticket, job)) = s.job {
            let Some(o) = crate::shopmoney::take(ticket) else { return };
            s.job = None;
            if !o.charged() {
                tracing::warn!("bribes: {job:?} not paid: {o:?}");
                menu::status(format!("Not paid: {}. Nothing was taken.", o.why()));
                return;
            }
            match job {
                Job::Clear { stars, price } => {
                    clear(image, [me[0], me[1]]);
                    start_grace(image, [me[0], me[1]], s);
                    let after = call(image + GET_WANTED, &[me[0], me[1]])[0] as u32 as i32;
                    tracing::info!("bribes: paid {} to clear {stars} stars: cash {} -> {}; wanted level now {after}", money(i64::from(price)), money(o.before), money(o.after));
                    s.say(format!("Paid {}. Your wanted level is cleared.", money(i64::from(price))));
                }
                Job::Look => {
                    start_look(image, [me[0], me[1]], s);
                    tracing::info!("bribes: paid {} for the look-away: cash {} -> {}", money(i64::from(look_price())), money(o.before), money(o.after));
                }
                Job::Road { price } => {
                    tracing::info!("bribes: paid {} to clear the road ({:.0} m to the marker): cash {} -> {}", money(i64::from(price)), s.distance, money(o.before), money(o.after));
                    start_road(image, [me[0], me[1]], s);
                }
            }
            return;
        }
        // An ask.
        let Some(key) = s.asked.take() else { return };
        let refuse = |why: &str| {
            tracing::info!("bribes: {key:#x} refused: {why}");
            menu::status(why.to_owned());
        };
        if s.objective {
            refuse("Not during a mission.");
            return;
        }
        let job = match key {
            CLEAR if s.stars <= 0 => {
                refuse("You are not wanted.");
                return;
            }
            CLEAR => Job::Clear { stars: s.stars, price: clear_price(s.stars) },
            ROAD if s.road.is_some() => {
                refuse("The road is already clear.");
                return;
            }
            ROAD if s.waypoint.is_none() => {
                refuse("Set a waypoint on the map first.");
                return;
            }
            ROAD if s.distance < road_min() => {
                refuse(&too_close());
                return;
            }
            ROAD if s.stars > 0 => {
                refuse("Clear your wanted level first.");
                return;
            }
            ROAD if s.look.is_some() => {
                refuse("The police are already looking away.");
                return;
            }
            ROAD => Job::Road { price: road_price(s.distance) },
            LOOK if s.road.is_some() => {
                refuse("The road is already clear.");
                return;
            }
            LOOK if s.look.is_some() => {
                refuse("The police are already looking away.");
                return;
            }
            LOOK if s.stars > 0 => {
                refuse("Clear your wanted level first.");
                return;
            }
            _ => Job::Look,
        };
        let price = match job {
            Job::Clear { price, .. } | Job::Road { price } => price,
            Job::Look => look_price(),
        };
        if menu::free() {
            match job {
                Job::Clear { .. } => {
                    clear(image, [me[0], me[1]]);
                    start_grace(image, [me[0], me[1]], s);
                    s.say("Your wanted level is cleared.".to_owned());
                }
                Job::Look => start_look(image, [me[0], me[1]], s),
                Job::Road { .. } => start_road(image, [me[0], me[1]], s),
            }
            return;
        }
        let inventory = call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        match crate::shopmoney::start(image, inventory, Ask::Charge(price), "a bribe") {
            Ok(ticket) => s.job = Some((ticket, job)),
            Err(why) => menu::status(format!("Not paid. {why}")),
        }
    }
}

/// The wanted level gone: set to 0 (the pending level too; CptnTrainer's clear
/// sets the level before the clear), then CLEAR_PLAYER_WANTED_LEVEL.
///
/// # Safety
/// As `call`, on the hook's script thread.
unsafe fn clear(image: usize, me: [u64; 2]) {
    // SAFETY: by contract.
    unsafe {
        call(image + SET_WANTED, &[me[0], me[1], 0]);
        call(image + CLEAR_WANTED, &[me[0], me[1]]);
        let before = (call(image + GET_WANTED_SCORE, &[me[0], me[1]])[0] as u32 as i32, call(image + INCIDENT_FOR_PED, &[me[0], me[1], 0, 0])[0] as u32 as i32);
        call(image + CLEAR_RECORD, &[me[0], me[1], 1]);
        call(image + ABSOLVE_CRIMES, &[me[0], me[1], 0, 0, 0]);
        call(image + ABSOLVE_WITNESSES, &[me[0], me[1], 0, 1]);
        call(image + ABSOLVE_RECOGNITION, &[me[0], me[1], 0, 0, 0]);
        call(image + END_LAW_RESPONSE, &[me[0], me[1]]);
        tracing::info!(
            "bribes: his record wiped (crimes, witnesses, recognition, the law's response): score {} -> {}, incident {} -> {}",
            before.0,
            call(image + GET_WANTED_SCORE, &[me[0], me[1]])[0] as u32 as i32,
            before.1,
            call(image + INCIDENT_FOR_PED, &[me[0], me[1], 0, 0])[0] as u32 as i32
        );
        if super::switch("LARP_BRIBES_DISCARD").as_deref() == Some("1") {
            call(image + DISCARD_CRIMES, &[me[0], me[1]]);
            tracing::info!("bribes test: his crimes discarded; incident now {}", call(image + INCIDENT_FOR_PED, &[me[0], me[1], 0, 0])[0] as u32 as i32);
        }
    }
}

/// The road kept clear begins: the ceiling kept, then 0; the time allowed:
/// the distance at 10 m/s and a minute, 10 minutes at most.
///
/// # Safety
/// As `call`, on the hook's script thread.
unsafe fn start_road(image: usize, me: [u64; 2], s: &mut State) {
    let Some(to) = s.waypoint else { return };
    // SAFETY: by contract.
    unsafe {
        let ceiling = take_grace_ceiling(s).unwrap_or_else(|| call(image + GET_MAX_WANTED, &[])[0] as u32 as i32);
        call(image + SET_MAX_WANTED, &[0]);
        call(image + POLICE_IGNORE, &[me[0], me[1], 1]);
        let secs = ((s.distance / cfg::get(K::ROAD_TIME_SPEED) as f32) as u64 + cfg::int(K::ROAD_TIME_SECONDS) as u64).min(cfg::int(K::ROAD_TIME_MOST) as u64 * 60);
        s.road = Some((Instant::now() + Duration::from_secs(secs), to, ceiling));
        s.removed = 0;
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        // (LARP_BRIBES_ROAD_MODEL=lowline: a test of the lowline's presets.)
        let model = match super::switch("LARP_BRIBES_ROAD_MODEL").as_deref() {
            Some("lowline") => LOWLINE,
            // (The law models seen, in turn per car: decided at each make.)
            Some("law") => 1,
            _ => RIOT,
        };
        if model == LOWLINE {
            learn_police_items(image, pos);
        }
        let spots = side_roads(image, pos, to);
        let borrowed = if model == RIOT || model == 1 { patrol_cars_near(image, pos) } else { Vec::new() };
        tracing::info!("bribes: {} side roads to close: {}", spots.len(), spots.iter().map(|(a, h, _)| format!("({:.0} {:.0} {:.0}) facing {:.0}", a[0], a[1], a[2], h)).collect::<Vec<_>>().join(", "));
        let mut b = BLOCKS.lock().unwrap_or_else(|e| e.into_inner());
        b.spots = spots;
        b.borrowed = borrowed;
        b.model = model;
        b.next = 0;
        b.onext = 0;
        b.active = true;
        tracing::info!("bribes: the road to ({:.0} {:.0}) kept clear for up to {secs} s ({:.0} m); the wanted ceiling was {ceiling}", to[0], to[1], s.distance);
        s.say("The road to your marker is clear.".to_owned());
    }
}

/// The side roads along the line to the marker: the line every 30 m moved
/// to its closest road node; at each node, 20 m to each side, the closest
/// node: a side road when it is within 10 m of that point, 12 m or more from
/// the route's node and square to the route within 60 degrees (run 775: the
/// cross streets 1-5 m off, the route itself 20 m off where there is none).
/// A car's place: 12 m into the side road, across it. The nearest 8 along
/// the way, none within 10 m of him.
///
/// # Safety
/// As `call`, on the hook's script thread.
unsafe fn side_roads(image: usize, pos: [f32; 3], to: [f32; 3]) -> Vec<([f32; 3], f32, [f32; 4])> {
    let closest_h = |at: [f32; 3]| -> Option<([f32; 3], f32)> {
        let q = place(at);
        let mut node = [0u64; 4];
        let mut heading = [0f32; 4];
        // SAFETY: by contract; out buffers of 32 bytes.
        let found = unsafe { call(image + CLOSEST_NODE_HEADING, &[q[0], q[1], node.as_mut_ptr() as u64, heading.as_mut_ptr() as u64, 1])[0] & 0xff != 0 };
        found.then(|| (unplace(&node), heading[0]))
    };
    let closest = |at: [f32; 3]| closest_h(at).map(|n| n.0);
    let flat = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
    let (dx, dy) = (to[0] - pos[0], to[1] - pos[1]);
    let len = (dx * dx + dy * dy).sqrt();
    // (Every 10 m: a junction is not missed between two samples.)
    let steps = ((len / 10.0) as usize).clamp(1, 200);
    let mut nodes: Vec<[f32; 3]> = Vec::new();
    for k in 0..=steps {
        let t = k as f32 / steps as f32;
        if let Some(n) = closest([pos[0] + dx * t, pos[1] + dy * t, pos[2] + (to[2] - pos[2]) * t]) {
            if nodes.last().is_none_or(|l| flat(*l, n) > 5.0) {
                nodes.push(n);
            }
        }
    }
    let (ux, uy) = (dx / len.max(1.0), dy / len.max(1.0));
    // The route's heading (0 north, 90 west).
    let route_h = (-ux).atan2(uy).to_degrees();
    let mut spots: Vec<([f32; 3], f32, [f32; 4], f32)> = Vec::new();
    // Why the probes were turned down: far from the probe, near the route,
    // not level, not square; and the headings of the square ones' neighbours.
    let mut why = [0u32; 4];
    for node in nodes.iter().copied() {
        for side in [-1.0f32, 1.0] {
            // Out from the route at 18, 26, 34 and 42 m (run 852: on the divided
            // boulevard 25 m out was still the boulevard): the first node that
            // runs square to the route and is level with this point is the
            // cross street; the car stands on it, across it.
            // (Run 853: the native's heading reads about 0 for every node, so
            // a cross street is told by its shape: 8 m further out the
            // closest node is another one, further out, level with this one.)
            let out = |p: [f32; 3]| (p[0] - node[0]) * uy * side - (p[1] - node[1]) * ux * side;
            let level = |p: [f32; 3]| ((p[0] - node[0]) * ux + (p[1] - node[1]) * uy).abs();
            for d in [18.0f32, 26.0, 34.0, 42.0] {
                let probe = [node[0] + uy * d * side, node[1] - ux * d * side, node[2]];
                let Some(np) = closest(probe) else { continue };
                if flat(np, probe) > 8.0 {
                    why[0] += 1;
                    continue;
                }
                if out(np) < 12.0 {
                    why[1] += 1;
                    continue;
                }
                if level(np) > 10.0 {
                    why[2] += 1;
                    continue;
                }
                let further = [node[0] + uy * (d + 8.0) * side, node[1] - ux * (d + 8.0) * side, node[2]];
                let goes_on = closest(further).is_some_and(|n2| flat(n2, np) > 4.0 && out(n2) > out(np) + 5.0 && level(n2) <= 10.0);
                if !goes_on {
                    why[3] += 1;
                    continue;
                }
                let nh = route_h + 90.0;
                if flat(np, pos) >= 10.0 && !spots.iter().any(|(o, _, _, _)| flat(*o, np) < 20.0) {
                    let along_route = (np[0] - pos[0]) * ux + (np[1] - pos[1]) * uy;
                    // The officer 3 m from the car toward the route, facing out
                    // along the side street.
                    let (ox, oy) = ((node[0] - np[0]) / flat(np, node), (node[1] - np[1]) / flat(np, node));
                    let officer = [np[0] + ox * 3.0, np[1] + oy * 3.0, np[2], ox.atan2(-oy).to_degrees().rem_euclid(360.0)];
                    spots.push((np, (nh + 90.0).rem_euclid(360.0), officer, along_route));
                }
                break;
            }
        }
    }
    tracing::info!("bribes: side roads: {} route nodes (route heading {route_h:.0}); probes turned down: far {}, near the route {}, not level {}, not going on outward {}; found {}", nodes.len(), why[0], why[1], why[2], why[3], spots.len());
    spots.sort_by(|a, b| a.3.total_cmp(&b.3));
    spots.into_iter().take(MAX_BLOCKS).map(|(a, h, o, _)| (a, h, o)).collect()
}

/// The cars across the side roads, on the maker thread: made one at a time
/// while the road is kept (lights on, no siren, frozen, locked), within the
/// script entity guard; all deleted when it ends.
///
/// # Safety
/// As `call`, on the maker's script thread.
pub(super) unsafe fn makers(image: usize, s: &mut Rooms, now: u64) {
    let Some(maker) = s.maker else { return };
    let mut b = BLOCKS.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: by contract, throughout.
    unsafe {
        let delete = |car: [u64; 2]| {
            if call(image + DOES_EXIST, &[car[0], car[1]])[0] & 0xff != 0 {
                call(image + SET_MISSION_ENTITY, &[car[0], car[1], 1, 1]);
                let mut v = car;
                call(image + DELETE_VEHICLE, &[v.as_mut_ptr() as u64]);
            }
        };
        // A car being made is waited for even when the road has ended, and
        // then deleted (one dropped half-made would be left in the street).
        if let Some((task, holder, since)) = b.task {
            let Some(r) = read(task, 0x40) else { return };
            let status = r.get(0x12).copied().unwrap_or(0);
            if !(status == 5 || status == 6 || status == 7 || now > since + 20_000) {
                return;
            }
            let e = [u64_at(&r, 0x28), u64_at(&r, 0x30)];
            let unpin: extern "win64" fn(*mut u64) = std::mem::transmute(image + TASK_UNPIN);
            let mut h = holder;
            unpin(h.as_mut_ptr());
            b.task = None;
            let spot = b.spots.get(b.next).copied();
            b.next += 1;
            let made = e[0] != 0 && call(image + DOES_EXIST, &[e[0], e[1]])[0] & 0xff != 0;
            if !made {
                tracing::warn!("bribes: a police car not made (status {status})");
            } else if !b.active {
                delete(e);
            } else {
                let items = if b.model == LOWLINE { police_items(image, e) } else { 0 };
                let law = call(image + IS_LAW_VEHICLE, &[e[0], e[1]])[0] & 0xff != 0;
                if b.model == LOWLINE {
                    let own = mod_items(image, e).len();
                    let pre = call(image + PREDEFINED_HASH, &[e[0], e[1], 0])[0] as u32;
                    tracing::info!("bribes: the lowline given {items} of the police lowline's {} mod items (it has {own}); predefined {pre:08x}; law flag {law}", POLICE_ITEMS.lock().unwrap_or_else(|e| e.into_inner()).len());
                }
                call(image + ON_GROUND, &[e[0], e[1], 0, 0, 0]);
                call(image + FREEZE, &[e[0], e[1], 1]);
                call(image + ENGINE_ON, &[e[0], e[1], 1, 1, 0]);
                call(image + SIREN_NO_DRIVER, &[e[0], e[1], 1]);
                call(image + MUTED_SIRENS, &[e[0], e[1], 1]);
                call(image + SIREN, &[e[0], e[1], 1]);
                call(image + SPECIAL_LIGHTS, &[e[0], e[1], 1]);
                // (Each car a state 1-5 in turn: which lights the bar.)
                let state = (b.cars.len() % 5 + 1) as u64;
                call(image + EMERGENCY_SIREN_STATE, &[e[0], e[1], state, 1, 0]);
                tracing::info!("bribes: car {} siren state {state}; siren on {}", b.cars.len() + 1, call(image + Addr(0x4a8_a7e0), &[e[0], e[1]])[0] & 0xff);
                call(image + DOORS_LOCKED, &[e[0], e[1], 2]);
                b.cars.push(e);
                if let Some((at, h, _)) = spot {
                    tracing::info!("bribes: police car {} across the side road at ({:.0} {:.0}) facing {h:.0}, made in {} ms, police look {law}; script entity table {:?}", b.cars.len(), at[0], at[1], now - since, super::script_pool(image));
                }
            }
            return;
        }
        if let Some((task, holder, since)) = b.otask {
            let Some(r) = read(task, 0x40) else { return };
            let status = r.get(0x12).copied().unwrap_or(0);
            if !(status == 5 || status == 6 || status == 7 || now > since + 20_000) {
                return;
            }
            let e = [u64_at(&r, 0x28), u64_at(&r, 0x30)];
            let unpin: extern "win64" fn(*mut u64) = std::mem::transmute(image + TASK_UNPIN);
            let mut h = holder;
            unpin(h.as_mut_ptr());
            b.otask = None;
            let o = b.spots.get(b.onext).map(|s| s.2);
            b.onext += 1;
            let made = e[0] != 0 && call(image + DOES_EXIST, &[e[0], e[1]])[0] & 0xff != 0;
            if made && !b.active {
                call(image + SET_MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                let mut v = e;
                call(image + DELETE_PED, &[v.as_mut_ptr() as u64]);
            } else if made {
                call(image + BLOCK_EVENTS, &[e[0], e[1], 1]);
                call(image + KEEP_TASK, &[e[0], e[1], 1]);
                call(image + SET_REL, &[e[0], e[1], u64::from(REL_PLAYER_ALLY)]);
                call(image + GIVE_LOADOUT, &[e[0], e[1], u64::from(OFFICER_LOADOUT), u64::from(LOADOUT_STAGE)]);
                if let Some(o) = o {
                    call(image + SET_HEADING, &[e[0], e[1], f(o[3])]);
                }
                call(image + SCENARIO_IN_PLACE, &[e[0], e[1], u64::from(OFFICER_STANCE), 0, 1, 0, f(-1.0), 0]);
                b.officers.push(e);
                tracing::info!("bribes: officer {} by his car, made in {} ms; script entity table {:?}", b.officers.len(), now - since, super::script_pool(image));
            } else {
                tracing::warn!("bribes: an officer not made (status {status})");
            }
            return;
        }
        if !b.active {
            if !b.cars.is_empty() || !b.officers.is_empty() {
                let (n, m) = (b.cars.len(), b.officers.len());
                for car in b.cars.drain(..) {
                    delete(car);
                }
                for o in b.officers.drain(..) {
                    if call(image + DOES_EXIST, &[o[0], o[1]])[0] & 0xff != 0 {
                        call(image + SET_MISSION_ENTITY, &[o[0], o[1], 1, 1]);
                        let mut v = o;
                        call(image + DELETE_PED, &[v.as_mut_ptr() as u64]);
                    }
                }
                tracing::info!("bribes: the {n} police cars and {m} officers across the side roads taken away");
            }
            b.spots.clear();
            b.next = 0;
            return;
        }
        if b.next >= b.spots.len() {
            // The cars made: an officer by each, one at a time.
            if b.onext >= b.cars.len().min(b.spots.len()) || !super::spawn_allowed(image) {
                return;
            }
            let Some(token) = token_of(maker.native, PED_TASK) else { return };
            let o = b.spots[b.onext].2;
            let q = place([o[0], o[1], o[2] + 0.3]);
            let cells = [OFFICER, q[0], q[1], f(o[3].to_radians()), 0, 1, 0, 0, 0, 1, 0, 0, u64::from(token)];
            let mut holder = [0u64; 4];
            let task = with_program(image, maker.native, || {
                let t = call(image + CREATE_PED, &cells)[0] as usize;
                if t != 0 {
                    let pin: extern "win64" fn(*mut u64, u64) = std::mem::transmute(image + TASK_PIN);
                    pin(holder.as_mut_ptr(), t as u64);
                }
                t
            })
            .unwrap_or(0);
            if task != 0 && holder[0] as u32 != 0 {
                b.otask = Some((task, holder, now));
            } else {
                b.onext += 1;
            }
            return;
        }
        // A borrowed patrol car first: its crew taken out, moved onto the spot.
        if b.next < b.borrowed.len() {
            let v = b.borrowed[b.next];
            let (at, h, _) = b.spots[b.next];
            b.next += 1;
            if call(image + DOES_EXIST, &[v[0], v[1]])[0] & 0xff == 0 {
                tracing::warn!("bribes: a borrowed patrol car is gone");
                return;
            }
            call(image + SET_MISSION_ENTITY, &[v[0], v[1], 1, 1]);
            for seat in [u32::MAX, 0, 1, 2] {
                let o = call(image + PED_IN_SEAT, &[v[0], v[1], u64::from(seat)]);
                let mut p = [o[0], o[1]];
                if p != [0; 2] {
                    call(image + SET_MISSION_ENTITY, &[p[0], p[1], 1, 1]);
                    call(image + DELETE_PED, &[p.as_mut_ptr() as u64]);
                }
            }
            let q = place([at[0], at[1], at[2] + 0.6]);
            call(image + SET_COORDS, &[v[0], v[1], q[0], q[1], 0, 0, 0, 0, 0]);
            call(image + SET_HEADING, &[v[0], v[1], f(h)]);
            call(image + ON_GROUND, &[v[0], v[1], 0, 0, 0]);
            call(image + FREEZE, &[v[0], v[1], 1]);
            call(image + ENGINE_ON, &[v[0], v[1], 1, 1, 0]);
            call(image + SIREN_NO_DRIVER, &[v[0], v[1], 1]);
            call(image + MUTED_SIRENS, &[v[0], v[1], 1]);
            call(image + SIREN, &[v[0], v[1], 1]);
            call(image + SPECIAL_LIGHTS, &[v[0], v[1], 1]);
            call(image + DOORS_LOCKED, &[v[0], v[1], 2]);
            b.cars.push(v);
            tracing::info!("bribes: the game's patrol car {} moved across the side road at ({:.0} {:.0}) facing {h:.0}", b.cars.len(), at[0], at[1]);
            return;
        }
        if !super::spawn_allowed(image) {
            return;
        }
        let Some(token) = token_of(maker.native, VEHICLE_TASK) else { return };
        let (at, h, _) = b.spots[b.next];
        let q = place([at[0], at[1], at[2] + 1.0]);
        // (The lowline: a variation hash in cell 3's low half, in turn.)
        let variation = if b.model == LOWLINE {
            let mut g = VARIATIONS.lock().unwrap_or_else(|e| e.into_inner());
            // (Run 857: none near to read: the four presets.)
            if g.0.is_empty() {
                g.0 = vec![0x0654_0d01, 0x1a46_5a63, 0x6616_79d0, 0xfc1e_fac3];
            }
            let v = g.0[g.1 % g.0.len()];
            g.1 += 1;
            v
        } else {
            0
        };
        if variation != 0 {
            tracing::info!("bribes: car {} made with variation {variation:08x}", b.next + 1);
        }
        let model = if b.model == 1 {
            let g = LAW_MODELS.lock().unwrap_or_else(|e| e.into_inner());
            if g.is_empty() {
                RIOT
            } else {
                let m = g[LAW_TURN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % g.len()];
                tracing::info!("bribes: car {} made as the law model {m:#018x}", b.next + 1);
                m
            }
        } else {
            b.model
        };
        let cells = [model, 0, 0, 0xffff_ffff_0000_0000 | u64::from(variation), q[0], q[1], f(h.to_radians()), 0x1_0100, 0, 1, 0xbf80_0000_0000_0000, 0, 0, u64::from(token)];
        let mut holder = [0u64; 4];
        let task = with_program(image, maker.native, || {
            let t = call(image + CREATE_VEHICLE, &cells)[0] as usize;
            if t != 0 {
                let pin: extern "win64" fn(*mut u64, u64) = std::mem::transmute(image + TASK_PIN);
                pin(holder.as_mut_ptr(), t as u64);
            }
            t
        })
        .unwrap_or(0);
        if task != 0 && holder[0] as u32 != 0 {
            b.task = Some((task, holder, now));
        } else {
            b.next += 1;
        }
    }
}

/// A law road car's model remembered for the session.
fn note_law_model(model: u64) {
    // (The lowline is known plain when made: runs 783-858.)
    if model == LOWLINE {
        return;
    }
    let mut g = LAW_MODELS.lock().unwrap_or_else(|e| e.into_inner());
    if !g.contains(&model) {
        g.push(model);
        tracing::info!("bribes: law model {model:#018x} noted ({} so far)", g.len());
    }
}

/// The game's patrol cars within 800 m (run 857: none within 500 m): law enforcement, no helicopter, boat,
/// plane or bike by class, nearest first, at most MAX_BLOCKS.
///
/// # Safety
/// As `call`, on the hook's script thread.
unsafe fn patrol_cars_near(image: usize, pos: [f32; 3]) -> Vec<[u64; 2]> {
    let mut found: Vec<([u64; 2], f32)> = Vec::new();
    // SAFETY: by contract, throughout.
    unsafe {
        let handle: extern "win64" fn(usize, *mut u64, i32) = std::mem::transmute(image + ENTITY_HANDLE);
        for (model, at, entry) in vehicles_near(image, pos, 800.0) {
            let mut v = [0u64; 2];
            handle(entry, v.as_mut_ptr(), 2);
            if v == [0; 2] || call(image + IS_LAW_VEHICLE, &[v[0], v[1]])[0] & 0xff == 0 || call(image + IS_MISSION_ENTITY, &[v[0], v[1]])[0] & 0xff != 0 {
                continue;
            }
            let class = call(image + CLASS_FROM_NAME, &[model])[0] as u32;
            if [8, 13, 14, 15, 16].contains(&class) || model == RIOT {
                continue;
            }
            note_law_model(model);
            let d = ((at[0] - pos[0]).powi(2) + (at[1] - pos[1]).powi(2)).sqrt();
            tracing::info!("bribes: the game's patrol car {model:#018x} at ({:.0} {:.0}), {d:.0} m off, class {class}: borrowed", at[0], at[1]);
            found.push((v, d));
        }
    }
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    found.into_iter().take(MAX_BLOCKS).map(|(v, _)| v).collect()
}

/// A vehicle's mod items (the managed array GET_MOD_ITEMS_ON_VEHICLE fills).
///
/// # Safety
/// As `call`, on a script thread.
unsafe fn mod_items(image: usize, v: [u64; 2]) -> Vec<u32> {
    let mut slot = 0u64;
    // SAFETY: by contract; the title writes the array's address to the slot.
    unsafe { call(image + GET_MOD_ITEMS, &[v[0], v[1], &mut slot as *mut u64 as u64]) };
    let Some(h) = read(slot as usize, 0x28) else { return Vec::new() };
    let n = u32::from_le_bytes([h[8], h[9], h[10], h[11]]) as usize;
    let size = u32::from_le_bytes([h[16], h[17], h[18], h[19]]) as usize;
    if !(1..=128).contains(&n) || !(4..=16).contains(&size) {
        return Vec::new();
    }
    read(slot as usize + 0x28, n * size).map(|d| (0..n).map(|i| u32::from_le_bytes([d[i * size], d[i * size + 1], d[i * size + 2], d[i * size + 3]])).collect()).unwrap_or_default()
}

/// The police lowline's items, read off the first ambient police lowline
/// within 400 m (kept for the session); the law vehicles near logged.
///
/// # Safety
/// As `call`, on the hook's script thread.
unsafe fn learn_police_items(image: usize, pos: [f32; 3]) {
    if !POLICE_ITEMS.lock().unwrap_or_else(|e| e.into_inner()).is_empty() {
        return;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let handle: extern "win64" fn(usize, *mut u64, i32) = std::mem::transmute(image + ENTITY_HANDLE);
        for (model, at, entry) in vehicles_near(image, pos, 400.0) {
            let mut v = [0u64; 2];
            handle(entry, v.as_mut_ptr(), 2);
            if v == [0; 2] || call(image + IS_LAW_VEHICLE, &[v[0], v[1]])[0] & 0xff == 0 {
                continue;
            }
            let items = mod_items(image, v);
            let mut slot = 0u64;
            call(image + GET_MOD_ITEMS, &[v[0], v[1], &mut slot as *mut u64 as u64]);
            let raw = read(slot as usize, 0x30).map(|b| b.iter().map(|x| format!("{x:02x}")).collect::<String>()).unwrap_or_default();
            let pre = [0u64, 1].map(|k| call(image + PREDEFINED_HASH, &[v[0], v[1], k])[0] as u32);
            let mut tags = 0u64;
            call(image + ALL_TAGS, &[v[0], v[1], &mut tags as *mut u64 as u64]);
            tracing::info!("bribes: a law vehicle {model:#018x} at ({:.0} {:.0}): {} mod items: {}; items slot {slot:#x} reads {raw}; predefined {:08x} / {:08x}; tags {tags:#018x}", at[0], at[1], items.len(), items.iter().take(40).map(|h| format!("{h:08x}")).collect::<Vec<_>>().join(" "), pre[0], pre[1]);
            if model == LOWLINE {
                let mut vs: Vec<u32> = pre.iter().copied().filter(|&h| h != 0 && h != u32::MAX).collect();
                vs.extend([0x0654_0d01u32, 0x1a46_5a63, 0x6616_79d0, 0xfc1e_fac3]);
                vs.dedup();
                *VARIATIONS.lock().unwrap_or_else(|e| e.into_inner()) = (vs, 0);
                if !items.is_empty() {
                    *POLICE_ITEMS.lock().unwrap_or_else(|e| e.into_inner()) = items;
                }
                return;
            }
        }
    }
}

/// A made lowline given the police lowline's items (its own others taken
/// off). How many it then has of them.
///
/// # Safety
/// As `call`, on a script thread.
unsafe fn police_items(image: usize, e: [u64; 2]) -> usize {
    let want = POLICE_ITEMS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if want.is_empty() {
        return 0;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        for _ in 0..3 {
            let have = mod_items(image, e);
            for h in have.iter().filter(|h| !want.contains(h)) {
                call(image + REMOVE_MOD_ITEM, &[e[0], e[1], u64::from(*h)]);
            }
            for h in want.iter().filter(|h| !have.contains(h)) {
                call(image + ADD_MOD_ITEM, &[e[0], e[1], u64::from(*h), 0]);
            }
        }
        let after = mod_items(image, e);
        want.iter().filter(|h| after.contains(h)).count()
    }
}

/// A made car given the patrol car's look: the preset found before, else
/// each of its possible presets in turn until the game calls it law
/// enforcement. Whether it is.
///
/// # Safety
/// As `call`, on a script thread.
unsafe fn police_look(image: usize, e: [u64; 2]) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    // SAFETY: by contract, throughout.
    unsafe {
        let law = |v: [u64; 2]| call(image + IS_LAW_VEHICLE, &[v[0], v[1]])[0] & 0xff != 0;
        if law(e) {
            return true;
        }
        let known = POLICE_PRESET.load(Relaxed);
        if known == u32::MAX {
            let mut g = PRESETS.lock().unwrap_or_else(|e| e.into_inner());
            if !g.0.is_empty() {
                let h = g.0[g.1 % g.0.len()];
                g.1 += 1;
                call(image + APPLY_PRESET, &[e[0], e[1], u64::from(h)]);
                tracing::info!("bribes: preset {h:08x} given (none sets the law flag; in turn)");
            }
            return false;
        }
        if known != 0 {
            call(image + APPLY_PRESET, &[e[0], e[1], u64::from(known)]);
            return law(e);
        }
        let mut slot = 0u64;
        call(image + GET_PRESETS, &[e[0], e[1], &mut slot as *mut u64 as u64]);
        let list: Vec<u32> = read(slot as usize, 0x28)
            .map(|h| (u32::from_le_bytes([h[8], h[9], h[10], h[11]]), u32::from_le_bytes([h[16], h[17], h[18], h[19]])))
            .filter(|&(n, size)| (1..=256).contains(&n) && (4..=16).contains(&size))
            .and_then(|(n, size)| read(slot as usize + 0x28, (n * size) as usize).map(|d| (0..n as usize).map(|i| u32::from_le_bytes([d[i * size as usize], d[i * size as usize + 1], d[i * size as usize + 2], d[i * size as usize + 3]])).collect()))
            .unwrap_or_default();
        tracing::info!("bribes: the car's possible presets ({} at {slot:#x}): {}", list.len(), list.iter().map(|h| format!("{h:08x}")).collect::<Vec<_>>().join(" "));
        *PRESETS.lock().unwrap_or_else(|e| e.into_inner()) = (list.clone(), 1);
        for h in list.iter().copied() {
            call(image + APPLY_PRESET, &[e[0], e[1], u64::from(h)]);
            if law(e) {
                POLICE_PRESET.store(h, Relaxed);
                tracing::info!("bribes: preset {h:08x} makes it a police car");
                return true;
            }
        }
        POLICE_PRESET.store(u32::MAX, Relaxed);
        if let Some(&h) = list.first() {
            call(image + APPLY_PRESET, &[e[0], e[1], u64::from(h)]);
        }
        tracing::info!("bribes: no preset makes it a police car; the cars get them in turn (this one {:08x})", list.first().copied().unwrap_or(0));
        false
    }
}

/// Moving traffic ahead taken away: each vehicle with a driver who is not the
/// player, not a mission entity, within 70 m ahead along the line to the
/// marker and 14 m of it; its driver and it deleted. Parked and empty cars
/// stay. The number taken.
///
/// # Safety
/// As `call`, on the hook's script thread.
unsafe fn sweep(image: usize, me: [u64; 2], pos: [f32; 3], to: [f32; 3]) -> u32 {
    let (dx, dy) = (to[0] - pos[0], to[1] - pos[1]);
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let (ux, uy) = (dx / len, dy / len);
    let mut n = 0;
    // SAFETY: by contract, throughout.
    unsafe {
        let mine = if call(image + IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0])[0] & 0xff != 0 {
            let v = call(image + VEHICLE_USING, &[me[0], me[1], 0]);
            [v[0], v[1]]
        } else {
            [0; 2]
        };
        let handle: extern "win64" fn(usize, *mut u64, i32) = std::mem::transmute(image + ENTITY_HANDLE);
        for (_, at, entry) in vehicles_near(image, pos, 90.0) {
            let (rx, ry) = (at[0] - pos[0], at[1] - pos[1]);
            let along = rx * ux + ry * uy;
            let side = (rx * uy - ry * ux).abs();
            if !(-5.0..=70.0).contains(&along) || side > 14.0 {
                continue;
            }
            let mut v = [0u64; 2];
            handle(entry, v.as_mut_ptr(), 2);
            if v == [0; 2] || v == mine || call(image + IS_MISSION_ENTITY, &[v[0], v[1]])[0] & 0xff != 0 {
                continue;
            }
            let d = call(image + PED_IN_SEAT, &[v[0], v[1], u64::from(u32::MAX)]);
            let mut driver = [d[0], d[1]];
            if driver == [0; 2] || driver == me {
                continue;
            }
            call(image + SET_MISSION_ENTITY, &[driver[0], driver[1], 1, 1]);
            call(image + DELETE_PED, &[driver.as_mut_ptr() as u64]);
            call(image + SET_MISSION_ENTITY, &[v[0], v[1], 1, 1]);
            call(image + DELETE_VEHICLE, &[v.as_mut_ptr() as u64]);
            n += 1;
        }
    }
    n
}

/// Part b's reading, logged: each GPS slot's point count; slot 0's points;
/// at each, the node properties, and 20 m to each side the closest road node
/// with its heading (a side road: one crossing the route's line); the
/// vehicles within 60 m with their models.
///
/// # Safety
/// As `call`, on the hook's script thread.
unsafe fn probe(image: usize, pos: [f32; 3], marker: Option<[f32; 3]>) {
    // SAFETY: by contract, throughout; out buffers of 32 bytes.
    unsafe {
        let counts: Vec<i32> = (0..4).map(|slot| call(image + ROUTE_POINTS, &[slot])[0] as u32 as i32).collect();
        tracing::info!("bribes probe: GPS route points by slot {counts:?}");
        let n = counts.first().copied().unwrap_or(0).clamp(0, 200);
        let mut points = Vec::new();
        for i in 0..n {
            let mut out = [0u64; 4];
            let ok = call(image + ROUTE_POINT, &[0, out.as_mut_ptr() as u64, i as u64])[0] & 0xff != 0;
            let p = unplace(&out);
            if ok {
                points.push(p);
            }
        }
        tracing::info!("bribes probe: slot 0 points read {} of {n}: {}", points.len(), points.iter().take(60).map(|p| format!("({:.0} {:.0} {:.0})", p[0], p[1], p[2])).collect::<Vec<_>>().join(" "));
        // No GPS route (run 772: 0 points in every slot with a marker set by
        // the test switch): the straight line to the marker every 40 m, each
        // sample moved to its closest road node.
        if points.is_empty() {
            if let Some(m) = marker {
                let (dx, dy) = (m[0] - pos[0], m[1] - pos[1]);
                let len = (dx * dx + dy * dy).sqrt();
                let steps = ((len / 40.0) as usize).clamp(1, 40);
                for k in 0..=steps {
                    let t = k as f32 / steps as f32;
                    let at = [pos[0] + dx * t, pos[1] + dy * t, pos[2] + (m[2] - pos[2]) * t];
                    let qa = place(at);
                    let mut node = [0u64; 4];
                    let mut heading = [0f32; 4];
                    if call(image + CLOSEST_NODE_HEADING, &[qa[0], qa[1], node.as_mut_ptr() as u64, heading.as_mut_ptr() as u64, 1])[0] & 0xff != 0 {
                        let np = unplace(&node);
                        if points.last().is_none_or(|l: &[f32; 3]| (l[0] - np[0]).powi(2) + (l[1] - np[1]).powi(2) > 25.0) {
                            points.push(np);
                        }
                    }
                }
                tracing::info!("bribes probe: the line's road nodes {}: {}", points.len(), points.iter().map(|p| format!("({:.0} {:.0} {:.0})", p[0], p[1], p[2])).collect::<Vec<_>>().join(" "));
            }
        }
        for (i, p) in points.iter().enumerate().take(40) {
            let next = points.get(i + 1).or_else(|| points.get(i.wrapping_sub(1))).copied().unwrap_or(*p);
            let (dx, dy) = (next[0] - p[0], next[1] - p[1]);
            let len = (dx * dx + dy * dy).sqrt().max(0.1);
            let (ux, uy) = (dx / len, dy / len);
            let route_h = (-ux).atan2(uy).to_degrees().rem_euclid(360.0);
            let q = place(*p);
            let (mut density, mut flags) = ([0i32; 4], [0i32; 4]);
            let props = call(image + NODE_PROPERTIES, &[q[0], q[1], density.as_mut_ptr() as u64, flags.as_mut_ptr() as u64])[0] & 0xff != 0;
            let mut sides = Vec::new();
            for side in [-1.0f32, 1.0] {
                let at = [p[0] + uy * 20.0 * side, p[1] - ux * 20.0 * side, p[2]];
                let qa = place(at);
                let mut node = [0u64; 4];
                let mut heading = [0f32; 4];
                let found = call(image + CLOSEST_NODE_HEADING, &[qa[0], qa[1], node.as_mut_ptr() as u64, heading.as_mut_ptr() as u64, 1])[0] & 0xff != 0;
                let np = unplace(&node);
                let off = ((np[0] - at[0]).powi(2) + (np[1] - at[1]).powi(2)).sqrt();
                let cross = ((heading[0] - route_h).rem_euclid(180.0) - 90.0).abs();
                sides.push(format!("{}: found {found} node ({:.0} {:.0}) {off:.0} m off, heading {:.0} (route {route_h:.0}, {:.0} from square)", if side < 0.0 { "right" } else { "left" }, np[0], np[1], heading[0], cross));
            }
            tracing::info!("bribes probe: point {i} ({:.0} {:.0}): properties {props} density {} flags {:#x}; {}", p[0], p[1], density[0], flags[0], sides.join("; "));
        }
        let handle: extern "win64" fn(usize, *mut u64, i32) = std::mem::transmute(image + ENTITY_HANDLE);
        let near: Vec<String> = vehicles_near(image, pos, 60.0)
            .iter()
            .map(|(m, at, entry)| {
                let mut v = [0u64; 2];
                handle(*entry, v.as_mut_ptr(), 2);
                let law = v != [0; 2] && call(image + IS_LAW_VEHICLE, &[v[0], v[1]])[0] & 0xff != 0;
                format!("{m:#018x} at ({:.0} {:.0}) class {}{}", at[0], at[1], call(image + CLASS_FROM_NAME, &[*m])[0] as u32, if law { " law" } else { "" })
            })
            .collect();
        tracing::info!("bribes probe: {} vehicles within 60 m: {}", near.len(), near.join(", "));
        // Every law vehicle within 800 m, by model and class (road cars noted).
        let law: Vec<String> = vehicles_near(image, pos, 800.0)
            .iter()
            .filter_map(|(m, at, entry)| {
                let mut v = [0u64; 2];
                handle(*entry, v.as_mut_ptr(), 2);
                (v != [0; 2] && call(image + IS_LAW_VEHICLE, &[v[0], v[1]])[0] & 0xff != 0).then(|| {
                    let class = call(image + CLASS_FROM_NAME, &[*m])[0] as u32;
                    if ![8, 13, 14, 15, 16].contains(&class) && *m != RIOT {
                        note_law_model(*m);
                    }
                    format!("{m:#018x} at ({:.0} {:.0}) class {class}", at[0], at[1])
                })
            })
            .collect();
        tracing::info!("bribes probe: {} law vehicles within 800 m: {}", law.len(), law.join(", "));
        // The officers' model: the people within 300 m the game calls police.
        let cops: Vec<String> = super::people_within(image, pos, 300.0)
            .into_iter()
            .filter(|(h, _, _)| call(image + IS_PED_A_COP, &[h[0], h[1]])[0] & 0xff != 0)
            .map(|(_, m, at)| format!("{m:#018x} at ({:.0} {:.0})", at[0], at[1]))
            .collect();
        tracing::info!("bribes probe: {} police officers within 300 m: {}", cops.len(), cops.join(", "));
    }
}

/// The clear's time to get away begins: the ceiling kept (unless the
/// look-away or the road keeps it), then 0, the police ignoring him.
///
/// # Safety
/// As `call`, on the hook's script thread.
unsafe fn start_grace(image: usize, me: [u64; 2], s: &mut State) {
    // SAFETY: by contract.
    unsafe {
        let other = s.look.is_some() || s.road.is_some();
        let ceiling = match s.grace {
            Some((_, c)) => c,
            None if other => -1,
            None => call(image + GET_MAX_WANTED, &[])[0] as u32 as i32,
        };
        if !other {
            call(image + SET_MAX_WANTED, &[0]);
            call(image + POLICE_IGNORE, &[me[0], me[1], 1]);
        }
        s.grace = Some((Instant::now() + Duration::from_secs(grace_secs()), ceiling));
        tracing::info!("bribes: {} s to get away; the wanted ceiling was {ceiling}", grace_secs());
    }
}

/// The ceiling the clear's time to get away kept, handed to a look-away or
/// a road bought in it (which put it back at their end).
fn take_grace_ceiling(s: &mut State) -> Option<i32> {
    let (end, c) = s.grace?;
    s.grace = Some((end, -1));
    (c >= 0).then_some(c)
}

/// Test: he is put 2.2 m from the driver's side of the nearest law vehicle
/// within 300 m that stands still, facing it.
///
/// # Safety
/// As `call`, on the hook's script thread.
unsafe fn to_patrol_car(image: usize, me: [u64; 2], pos: [f32; 3]) -> bool {
    // SAFETY: by contract, throughout.
    unsafe {
        let handle: extern "win64" fn(usize, *mut u64, i32) = std::mem::transmute(image + ENTITY_HANDLE);
        let mut best: Option<([u64; 2], [f32; 3], f32)> = None;
        for (_, at, entry) in vehicles_near(image, pos, 300.0) {
            let mut v = [0u64; 2];
            handle(entry, v.as_mut_ptr(), 2);
            if v == [0; 2] || call(image + IS_LAW_VEHICLE, &[v[0], v[1]])[0] & 0xff == 0 {
                continue;
            }
            let speed = f32::from_bits(call(image + SPEED, &[v[0], v[1]])[0] as u32);
            let d = ((at[0] - pos[0]).powi(2) + (at[1] - pos[1]).powi(2)).sqrt();
            tracing::info!("bribes test: a law vehicle at ({:.0} {:.0}), {d:.0} m off, speed {speed:.1}", at[0], at[1]);
            if speed <= 1.0 && best.is_none_or(|b| d < b.2) {
                best = Some((v, at, d));
            }
        }
        let Some((v, at, d)) = best else {
            tracing::info!("bribes test: no law vehicle standing still within 300 m");
            return false;
        };
        let h = f32::from_bits(call(image + GET_HEADING, &[v[0], v[1]])[0] as u32);
        let r = h.to_radians();
        let spot = [at[0] - r.cos() * 2.2, at[1] - r.sin() * 2.2, at[2]];
        let q = place(spot);
        call(image + SET_COORDS, &[me[0], me[1], q[0], q[1], 0, 0, 0, 0, 0]);
        let face = (-(at[0] - spot[0])).atan2(at[1] - spot[1]).to_degrees();
        call(image + SET_HEADING, &[me[0], me[1], f(face)]);
        let driver = call(image + PED_IN_SEAT, &[v[0], v[1], u64::from(u32::MAX)]);
        tracing::info!("bribes test: put by the patrol car at ({:.1} {:.1}), {d:.0} m from where he was, facing {face:.0}; its heading {h:.0}; an officer in the driver's seat: {}", at[0], at[1], driver[0] != 0);
        // Y pressed 1.5 s and 3.5 s on through the run's live input file.
        if let Some(live) = std::env::var_os("LARP_INPUT_LIVE").map(std::path::PathBuf::from) {
            let _ = std::thread::Builder::new().name("bribes steal".into()).spawn(move || {
                for wait in [1.5f32, 2.0] {
                    std::thread::sleep(Duration::from_secs_f32(wait));
                    let tmp = live.with_extension("tmp");
                    if std::fs::write(&tmp, "0s press Y 400\n").is_ok() {
                        let _ = std::fs::rename(&tmp, &live);
                    }
                }
            });
        }
        true
    }
}

/// The look-away begins: the ceiling kept to put back, then 0.
///
/// # Safety
/// As `call`, on the hook's script thread.
unsafe fn start_look(image: usize, me: [u64; 2], s: &mut State) {
    // SAFETY: by contract.
    unsafe {
        // (A look-away already on keeps the first ceiling; one bought in the
        // clear's time to get away takes the ceiling the clear kept.)
        let ceiling = s.look.map_or_else(|| take_grace_ceiling(s).unwrap_or_else(|| call(image + GET_MAX_WANTED, &[])[0] as u32 as i32), |l| l.1);
        call(image + SET_MAX_WANTED, &[0]);
        call(image + POLICE_IGNORE, &[me[0], me[1], 1]);
        let minutes = State::look_minutes();
        s.look = Some((Instant::now() + Duration::from_secs(minutes * 60), ceiling));
        tracing::info!("bribes: the police look away for {minutes} min; the wanted ceiling was {ceiling}");
        s.say(format!("The police will look away for {minutes} {}.", if minutes == 1 { "minute" } else { "minutes" }));
    }
}

/// A load or a new session: the look-away ends without a trace (not saved).
pub(crate) fn reset() {
    if let Ok(mut g) = STATE.lock() {
        if let Some(s) = g.as_mut() {
            if s.look.is_some() {
                tracing::info!("bribes: a load ends the look-away");
            }
            // (Ended on the next tick: the ceiling put back, the line shown.)
            if let Some((_, ceiling)) = s.look {
                s.look = Some((Instant::now(), ceiling));
            }
            if let Some((_, to, ceiling)) = s.road {
                s.road = Some((Instant::now(), to, ceiling));
            }
            if let Some((_, ceiling)) = s.grace {
                s.grace = Some((Instant::now(), ceiling));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices() {
        assert_eq!([0, 1, 2, 3, 4, 5].map(clear_price), [0, 5_000, 10_000, 20_000, 40_000, 80_000]);
        assert!(is_ours(CLEAR) && is_ours(LOOK) && is_ours(ROAD) && !is_ours(0x4247_0001));
        // $5,000 and $10 a metre, to the nearest $500, at most $60,000.
        assert_eq!([0.0, 100.0, 640.0, 1234.0, 6000.0].map(road_price), [5_000, 6_000, 11_500, 17_500, 60_000]);
        assert_eq!(distance_text(640.0), "640 m");
        assert_eq!(distance_text(1234.0), "1.2 km");
        assert!(detail(CLEAR).is_some_and(|d| !d.1.contains('!')) && detail(LOOK).is_some());
    }
}
