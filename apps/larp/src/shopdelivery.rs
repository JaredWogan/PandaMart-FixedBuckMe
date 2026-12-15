//! My Vehicles can deliver a purple Coquette D10 without wheels or a front
//! bumper. Only consider that specific assembly on a personal vehicle.
//! Runs 081515 and 082637 produced the same 126 part IDs in two independent runs.
use super::{
    APPLY_PRESET, DOES_EXIST, GET_COORDS, PRESETS, array_u32, call, copy, items_on, unplace,
};
use crate::shop::{self, INVENTORY_ID_FROM_PED};
use std::sync::{LazyLock, Mutex};

const D10_SPEC: u32 = 0xe7f2_4dfc;
const D10_MODEL: u64 = 0x96f7_9e5e_3405_b7e9;
const D10_FACTORY: u32 = 0xfd43_4ea4;

fn parts_hash(parts: &mut [u32]) -> u64 {
    parts.sort_unstable();
    parts.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &id| {
        (hash ^ u64::from(id)).wrapping_mul(0x100_0000_01b3)
    })
}

fn incomplete(parts: &mut [u32]) -> bool {
    matches!(parts.len(), 125 | 126) && incomplete_build(parts.len(), parts_hash(parts))
}

fn incomplete_build(count: usize, hash: u64) -> bool {
    // Same observed D10 setup before and after registration removes
    // exactly one ADVANCED_TRACKER. No other missing item qualifies.
    matches!((count, hash), (126, 0x4e0f_ba66_b573_74f7) | (125, 0xb0d8_ea0c_9173_194c))
}

#[derive(Default)]
struct Watch {
    generation: u64,
    next: u64,
    vehicles: Vec<Seen>,
    registration: shop::registration::Watch,
}

struct Seen {
    handle: [u64; 2],
    item: [u32; 4],
    stage: Stage,
}

#[derive(PartialEq)]
enum Stage {
    Confirm,
    ReadBack,
    Done,
}

/// # Safety
/// Called from the rooms maker thread inside the game's script context.
pub(in crate::shoprooms) unsafe fn tick(image: usize, me: [u64; 2], now: u64) {
    static WATCH: LazyLock<Mutex<Watch>> = LazyLock::new(Default::default);
    let Ok(mut watch) = WATCH.try_lock() else {
        return;
    };
    let generation = crate::modsave::generation();
    if watch.generation != generation {
        *watch = Watch {
            generation,
            ..Default::default()
        };
    }
    if now < watch.next || !crate::modsave::ready() {
        return;
    }
    watch.next = now + 1500;
    // SAFETY: the game supplies the player and current inventory. Check each
    // live handle's inventory tie before reading or changing its setup.
    unsafe {
        let inv = call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        if inv & 0xf000_0000 != 0xc000_0000 {
            return;
        }
        let owned = shop::children(image, inv, shop::personal_storage());
        watch.registration.refresh(image, inv, generation, now, &owned);
        let d10 = owned.iter().any(|v| v.id == D10_SPEC);
        if !d10 {
            watch.vehicles.clear();
        }
        if !d10 && watch.registration.empty() {
            return;
        }
        watch
            .vehicles
            .retain(|v| call(image + DOES_EXIST, &v.handle)[0] & 0xff != 0);
        let at = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        watch.registration.boats.phone(crate::shop::now_ms(), at);
        let range = if watch.registration.boats.pending() { 250.0 } else { 100.0 };
        let near = super::super::vehicles_near(image, at, range);
        for &(model, pos, entry) in &near {
            if !(d10 && model == D10_MODEL) && !watch.registration.tracks(model) {
                continue;
            }
            let h = super::super::entity_handle(image, entry);
            if h == [0; 2] {
                continue;
            }
            let (owner, item) = copy::tie_of(image, h);
            if owner != inv || item == [0; 4] {
                continue;
            }
            if let Some(order) = watch.registration.delivered_boat(image, inv, item, model) {
                if generation == crate::modsave::generation() && crate::modsave::ready() {
                    watch.registration.boats.poll(image, generation, now, order, h, at, pos, &near);
                }
            }
            // Keep ordinary registration and D10 fixes at their original range.
            if (at[0] - pos[0]).hypot(at[1] - pos[1]) >= 100.0 {
                continue;
            }
            watch.registration.live(image, generation, inv, h, item, model);
            if !d10 || model != D10_MODEL {
                continue;
            }
            let known = watch
                .vehicles
                .iter_mut()
                .find(|v| v.handle == h && v.item == item);
            if known.as_ref().is_some_and(|v| v.stage == Stage::Done) {
                continue;
            }
            // Inventory items and live ties have different word prefixes.
            // Compare the serial pair in the player's own personal storage.
            if !owned
                .iter()
                .any(|v| v.id == D10_SPEC && v.guid[2..] == item[2..])
            {
                continue;
            }
            let mut parts = items_on(image, h);
            if std::env::var_os("LARP_LOT_TEST").is_some() {
                let hash = parts_hash(&mut parts);
                tracing::info!(
                    "delivery: D10 check {:08x}:{:08x}, {} parts, hash {hash:016x}",
                    item[2],
                    item[3],
                    parts.len()
                );
            }
            if parts.is_empty() {
                continue;
            }
            let Some(v) = known else {
                // Wait for a second sample so that streaming has time to finish.
                if incomplete(&mut parts) {
                    tracing::info!(
                        "delivery: D10 {:08x}:{:08x} has the incomplete factory setup",
                        item[2],
                        item[3]
                    );
                    watch.vehicles.push(Seen {
                        handle: h,
                        item,
                        stage: Stage::Confirm,
                    });
                }
                continue;
            };
            if v.stage == Stage::ReadBack {
                tracing::info!(
                    "delivery: D10 {:08x}:{:08x} after preset: {} parts, original fault {}",
                    item[2],
                    item[3],
                    parts.len(),
                    incomplete(&mut parts)
                );
                v.stage = Stage::Done;
                continue;
            }
            if !incomplete(&mut parts) {
                v.stage = Stage::Done;
                continue;
            }
            let mut out = 0u64;
            call(image + PRESETS, &[h[0], h[1], &mut out as *mut u64 as u64]);
            let presets = array_u32(out);
            if !presets.contains(&D10_FACTORY) || crate::modsave::generation() != generation {
                if std::env::var_os("LARP_LOT_TEST").is_some() {
                    tracing::info!("delivery: D10 available presets {presets:x?}");
                }
                continue;
            }
            // One application per live car. No writes to the garage record,
            // no replacement vehicle, no charge, and no changes to other kits.
            call(image + APPLY_PRESET, &[h[0], h[1], u64::from(D10_FACTORY)]);
            v.stage = Stage::ReadBack;
            tracing::info!(
                "delivery: D10 {:08x}:{:08x} applied factory preset {D10_FACTORY:08x}",
                item[2],
                item[3]
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delivery_ids_match_the_catalogue() {
        assert_eq!(shop::spec_item_of("coquette4"), Some(D10_SPEC));
        assert_eq!(super::super::mm3("coquette4"), D10_MODEL);
    }

    #[test]
    fn wheel_repair_survives_tracker_removal_and_ignores_repaired_builds() {
        assert!(incomplete_build(126, 0x4e0f_ba66_b573_74f7));
        assert!(incomplete_build(125, 0xb0d8_ea0c_9173_194c));
        assert!(!incomplete_build(125, 0x4e0f_ba66_b573_74f7));
        assert!(!incomplete_build(125, 0xb0d8_ea0c_9173_194d));
        assert!(!incomplete_build(154, 0x7897_6a49_1f20_5de9));
        assert!(!incomplete_build(153, 0x16ef_202a_4bc1_61be));
    }

    #[test]
    fn a_part_count_alone_never_selects_a_repair() {
        assert!(!incomplete(&mut [0; 126]));
        assert!(!incomplete(&mut [0; 152]));
        assert_eq!(parts_hash(&mut [1, 3, 2]), parts_hash(&mut [2, 1, 3]));
        assert_ne!(parts_hash(&mut [1, 3, 2]), parts_hash(&mut [1, 3, 4]));
    }
}
