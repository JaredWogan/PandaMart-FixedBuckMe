# PandaMart v7

[**Full install ZIP**](https://github.com/Leering/PandaMart/releases/download/v7/PandaMart-v7.zip) · [**DLL only (v6.5 through v6.8 catalog required)**](https://github.com/Leering/PandaMart/releases/download/v7/phonemod-v7.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v7) · [View the showcase](https://Leering.github.io/PandaMart/)

PandaMart runs in offline story mode on Windows. Install VISE separately for the Pandakea phone icon. **Enable only one PandaMart DLL.**

## New players

1. Close the game and back up your saves. Use stock [VODKA](https://github.com/skuza-oss/vodka) with **Native mods** enabled.
2. Extract [PandaMart-v7.zip](https://github.com/Leering/PandaMart/releases/download/v7/PandaMart-v7.zip). Copy the extracted `mods` folder into the folder containing `vodka.exe`. Merge the folders if asked.
3. Check that `mods\phonemod-v7.dll` is enabled in **Mods**. Start story mode, open the phone and press **A** on the PandaMart icon. Without VISE you can also press **Y** on the phone home screen.

The full ZIP includes the DLL, settings, 266 catalog photos and the matching source. All 662 furniture photos are in the DLL. You supply the game and VODKA. If you have the old ready-to-run edition, use a separate stock VODKA install. The old edition already has PandaMart built in.

On NVIDIA systems, stock VODKA checks its driver profile at startup and writes the shader heap setting if needed.

## Updating PandaMart

1. Close the game. Back up your game saves, `phonemod-saves` and `mods\pandamart.ini`. Keep both sets of saves in place.
2. Move older PandaMart plugins (`phonemod*.dll` or `phonemod.asi`) out of your mods folders. Leave other mods alone.
3. **Already have the full v6.5 through v6.8 catalog?** Copy just [phonemod-v7.dll](https://github.com/Leering/PandaMart/releases/download/v7/phonemod-v7.dll) into `mods`. The 266 catalog photos are the same.
   - Otherwise, extract the [full v7 ZIP](https://github.com/Leering/PandaMart/releases/download/v7/PandaMart-v7.zip). Merge its `mods` folder beside `vodka.exe` and replace old catalog files. Choose **Skip** for `pandamart.ini` to keep your settings.
4. Check that `phonemod-v7.dll` is the only PandaMart plugin enabled. Running two versions at once can hide map markers.

**Custom settings** carry over. Missing prices use their defaults. To set your own dealer prices, copy the `[dealer]` section from the v7 ZIP into your `pandamart.ini` while the game is closed. Each price covers one order. Use `0` for a free order or `default` to restore its price.

[Installation help](PandaMartDLL/README.txt) covers older saves, VISE, ViceHook and the target game build.

## What's new in v7

The captain is in charge of the ship. Your legs report to you.

- **Walking on board.** The game handles walking, turning and sprinting on supported decks. The floor moves with the hull while you steer your character.
- **Lift rides.** The lift waits for your footing to settle before moving. This reduces the dip when you step in from the lower decks.
- **Pool deck.** The captain can keep the ship moving between waves after checking the water below and the route ahead. This addresses a brief pause that showed up near the pool.
- **Backup controls.** If the moving floors are unavailable, the previous walking controls stay on. Reaching a wall or the edge of a mapped walkway can also switch you back for the rest of that boarding.

We tested 14 routes with scripted controller input, including the lower stairs and both lifts. We also checked walking, sprinting, turning and opening the weapon wheel at anchor and under sail.

**Cruise ship beta. No refunds.** Some rooms and routes are unfinished. You may still feel an occasional hitch on board. To use the previous walking controls, add `PHONEMOD_CRUISE_NATIVE_WALK=0` to `mods\phonemod.ini` and restart the game.

## Included from v6.8

- **Smoother sailing.** The hull, decks and crew stay in sync when the game skips an update. You should feel fewer jolts while walking, sprinting or turning on board.
- **Fewer stalled trips.** If the ship stops making progress while you're far from the helm, the captain can resume the trip after checking for open water and obstacles.

## Included from v6.7

Your itinerary is your business. Our couriers have also been reminded which way the exit is.

- **Vehicles** — PandaMart removes six known tracker types from verified purchases, including boats and hangar pickups. It rechecks after factory presets. For a vehicle you already own, request it again.
- **Private Panda Island** — The vault can pay into an empty BuckMe account. Pending deposits are checked before cash is cleared, including on reload. Couriers turn to face the exit after dropping off the bags.

## Included from v6.6

We put the driver, the tailor and the medics under **Services**. From **Vehicles**, press **LB** twice to get there.

- **Private transport** handles free car and helicopter pickups. Set a waypoint, then call a chauffeur from the roadside or a helicopter from open ground. For a flight, pick a destination at least 100 m away. Follow the pickup marker and hold **Y** to board.
- **PandaMed Platinum** costs $500,000 once by default. Pick your main home, then open **Services → Medical cover**. Taking fresh damage on foot at 35% health or less can bring up to six armed medics by helicopter or armored truck. If you see **Meet the armored truck outside**, leave the building. You have 45 seconds from ground dispatch to board. After a truck drop-off at your front door, stay there for a few seconds to go inside or walk away to stay outdoors. Your wanted level can follow you home.
- **Arms dealer** brings **Arms & Atelier** to your street. Stand near a road on foot and choose **Call dealer**. When the truck parks, hold **Y** at the driver's window to browse weapons, ammunition, suit jackets, trousers and watches. Press **A** to review the price before you confirm. If the truck can't park, try another street.
- **Clear the Road** can staff up to 20 posts. Patrols hold their corners as you approach, and reserve units check your return lane before setting up during a U-turn. Coverage varies by street.
- **Payments** include fixes for shared balances and partial refunds. If you're unsure an order went through, check your inventory and balance before trying again.

**Cruise Ship Beta** gets changes to walking on deck. Some turns are still uneven and interiors and textures are unfinished. Back up your save before buying. No refunds.

## Included from v6.5

- **Pandakea** has 662 photographed items across 124 departments. Preview, rotate and place furniture in a home you own. You pay when you confirm. Move supported upgrades or put them in storage and bring them back for free.
- **BuckMe** checks large balances and business payouts after sleep and reload. Buying a sandwich to prove you have money was never company policy.
- **Helicopter pickups** can use your purchased Panda Key helipad.
- **The phone** has separate PandaMart and Pandakea icons with VISE. There are 13 language catalogs. Some department names and descriptions remain in English.

## Included from v6

**Panda Key Private Island** starts at $8,500,000 under **Homes**. Buy each upgrade separately.

| Upgrade | Default price | What you get |
| --- | ---: | --- |
| Mansion | $3,500,000 | Glass-fronted villa and a place for the vault |
| Helipad | $350,000 | A raised pad and an updated landing marker |
| Private dock | $250,000 | A pier with a walkable approach |
| Roving security | $450,000 | Three contractors patrol separate routes |
| Workout area | $150,000 | Both kettlebells, treadmill and bench press |

The first four upgrades unlock **Sell all stock (-20%)**. The gym is optional. The sale pays 80% of the buyer price before distance bonuses. Wait in the mansion hall to see the couriers carry each bag into the vault. Hold **Y** at the back of the vault to deposit into BuckMe. Excess stays in the vault.

- **Pets** has its own tab. Cats and dogs can live at any regular home. Other available animals require an upper or luxury home.
- **Buy PandaMart** under Businesses for $500,000,000. The default dividend is $2,500,000 per in-game day.
- **Set waypoint** on a location page to mark its entrance. Find Vice Seven Condo at the ground-floor lobby.
- **Close** dismisses the floating list. Lifts move the weights, and pilots search farther out at your destination.
- **Bodyguards** leave when dismissed or unpaid. Your Panda Key patrol keeps its own roster.

## Cars work but businesses stay unavailable

If `phonemod.log` says `business: off`, close the game. Restart with only PandaMart enabled and try the coffee shop. If it works, turn the other mods back on one by one. If it still fails, share a fresh log with personal details removed. Keep your save.

## ViceHook and VISE

Standalone ViceHook is optional. We tested PandaMart v6.5 with ACDevkit ViceHook 0.3.5 alone and alongside VISE 0.6.0. VISE gives PandaMart and Pandakea separate phone icons. Without VISE, select **Edit furniture** at a supported home and press **Y** or **F** to open the catalog.

If you see a startup warning naming ViceHook, save `phonemod.log`, close the game and disable the standalone copy named in the warning. Keep VISE's bridge enabled.

## Included from v5.2

The two v5.2 homes include a map marker and two photos. Choose **Customize** for a wardrobe, housekeeper and gym equipment. Set a property as your main home to use its cash stash.

| Home | Price | Getting inside |
| --- | ---: | --- |
| [Star Point House](img/504d4805.png) | $1,650,000 | Hold **Y** at the villa's front doors. Take the stairs to the roof. The glass door opens for the owner. |
| [Little Cuba Upstairs](img/504d4806.png) | $65,000 | Take the courtyard stairs and hold **Y** at the south apartment on the upper balcony. The previous tenant left the computer. |

## Included from v5.1

- **Two new Empire yards** — Once you own a business, open **Drugs → Empire** to find Westline Warehouse ($2,400,000) and Northwood Sawmill ($3,000,000). When stock is ready, walk to the outdoor marker without carrying any stock and hold **Y** at the **Load** prompt. Each site has six upgrades. Buy equipment, staff and security on the listing, then open **Upgrades** for Bulk supplier, Premium product and Bigger stockroom.
- **Business income while you sleep** — Time spent sleeping now counts toward each legal business's daily BuckMe deposit. If a full day of earnings comes due overnight, PandaMart processes the deposit before the bed saves your game.
- **Party Boat** — The cruise ship slows to a maximum of 7.5 m/s with Party Boat installed to help the dancers stay on deck during turns. Without the upgrade the limit stays at 12 m/s. The [cruise ship is still in beta](#cruise-ship-beta).

**Known issue with large BuckMe balances** — After an Empire sale, the game can show an account limit warning even when the payment went through. Check your balance before trying again. The $1 billion cap still applies.

## Also included from v5

- **Aircraft** — Buy **Homes → Garages → Northern Airfield & Hangar** for $1,500,000. Buy a supported plane or helicopter under **Vehicles**. On foot at the Northern Airfield marker, open its listing and choose **Request aircraft**. Aircraft use the hangar instead of a road garage. The same deed covers runway trespassing at Vice City Airport while you have no wanted level and no mission is active. Existing stars and other crimes still count.
- **Three homes** — Gellhorn Motor Lodge ($35,000), East Grace House ($395,000) and Vice Seven Sky Loft ($1,800,000) join the catalog. Open **Customize** for each home's upgrades. Watson Bay House owners can also try the gate or yard entrance. Hold **Y** at the prompt.
- **Private properties** — PandaMart clears ambient occupants from owned rooms and their immediate grounds as you visit. Hired teams, companions, police and mission characters stay. Delights Cabaret now uses the same automatic rule. At Gellhorn, use the marked front doors facing the parking lot.
- **Seven new businesses** — Legal businesses automatically deposit full days of earnings into your unlocked BuckMe account. Hold **Y** on site to collect early. If the bank is full, the business holds up to two days of earnings, or four with the Night safe.
- **VISE phone support** — PandaMart uses the native VISE phone API when available. Choose the PandaMart icon on the page where VISE places it. The standalone DLL still works without VISE.
- **Vehicle removal** — In **My Vehicles**, refresh the parked list and check the garage and serial before choosing **Review removal**. **Remove permanently** cannot be undone and pays no refund.
- **Custom prices** — Edit `[vehicles]` and `[garages]` in `mods\pandamart.ini` while the game is closed. Use a model name such as `bmx = 1234` or `mammatus = 7654`. Use `default` for a model's regular price. Older settings files still work.

### Home gyms

Select a home you own and open **Customize**. You keep gym equipment you paid for in earlier versions.

| Home tier | Available equipment |
| --- | --- |
| Budget, including Little Cuba Upstairs and Gellhorn Motor Lodge | One 35 lb kettlebell |
| Mid-range, including East Grace House | 35 lb kettlebell and treadmill |
| High-end, including Star Point House and Vice Seven Sky Loft | 35 lb and 53 lb kettlebells, treadmill and bench press with barbell |

Pegassi Penthouse includes its original gym. You can add the bench press separately. Vice Seven Condo now uses mid-range pricing. Previously purchased equipment stays available.

### Cruise ship beta

**$15,000,000 in game. No refunds.** Interiors and textures are incomplete. Some routes are unfinished, and movement can be uneven while the ship turns. Back up your save before buying.

Open **Vehicles → Boats → Cruise ship** and choose **Go aboard**. Choose one of six destinations or set a map waypoint and select **Sail to waypoint**. The captain may stop short in shallow water. Use the left stick to walk, the right stick to look and **Y** at the lift prompts. Select **Go ashore** to return to the Dalton Island jetties.

Optional upgrades include **Private Security** ($2,000,000), **Party Boat** ($500,000) and **Cash Stashes** ($250,000). Stash points near the helm, deck 4 lifts and deck 3 stores share your home stash balance.

## Help

- **Missing app or map icons?** Check **Mods** for duplicate PandaMart versions. For-sale markers appear on the full map. Nearby properties you own also appear on the minimap.
- **Using VISE?** Leave the grid icon enabled. Remove any old `LARP_SHOP_PHONE_GRIDAPP=0` line in `mods\phonemod.ini`. If VISE loads late, try `PHONEMOD_VISE=1` in that file and leave the optional VISE native tracer off.
- **Reporting a problem?** Open **Settings → Game & Paths → Data Directory** in VODKA. Copy `phonemod.log` before restarting. If you use VISE, include `vise.log` from the same launch and both version numbers. Remove personal details before sharing.

## Earlier versions

**v6.8** · [Full install ZIP](https://github.com/Leering/PandaMart/releases/download/v6.8/PandaMart-v6.8.zip) · [DLL update](https://github.com/Leering/PandaMart/releases/download/v6.8/phonemod-v6.8.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v6.8) · [Source](https://github.com/Leering/PandaMart/archive/refs/tags/v6.8.zip) · [Build assets](https://github.com/Leering/PandaMart/releases/download/v6.8/PandaMart-v6.8-build-assets.zip)

**v6.7** · [Full install ZIP](https://github.com/Leering/PandaMart/releases/download/v6.7/PandaMart-v6.7.zip) · [DLL update](https://github.com/Leering/PandaMart/releases/download/v6.7/phonemod-v6.7.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v6.7) · [Source](https://github.com/Leering/PandaMart/archive/refs/tags/v6.7.zip) · [Build assets](https://github.com/Leering/PandaMart/releases/download/v6.7/PandaMart-v6.7-build-assets.zip)

**v6.6** · [Full install ZIP](https://github.com/Leering/PandaMart/releases/download/v6.6/PandaMart-v6.6.zip) · [DLL update](https://github.com/Leering/PandaMart/releases/download/v6.6/phonemod-v6.6.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v6.6) · [Source](https://github.com/Leering/PandaMart/archive/refs/tags/v6.6.zip) · [Build assets](https://github.com/Leering/PandaMart/releases/download/v6.6/PandaMart-v6.6-build-assets.zip)

**v6.5** · [Full install ZIP](https://github.com/Leering/PandaMart/releases/download/v6.5/PandaMart-v6.5.zip) · [DLL update](https://github.com/Leering/PandaMart/releases/download/v6.5/phonemod-v6.5.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v6.5) · [Source](https://github.com/Leering/PandaMart/archive/refs/tags/v6.5.zip) · [Build assets](https://github.com/Leering/PandaMart/releases/download/v6.5/PandaMart-v6.5-build-assets.zip)

**v6** · [Full install ZIP](https://github.com/Leering/PandaMart/releases/download/v6/PandaMart-v6.zip) · [DLL update](https://github.com/Leering/PandaMart/releases/download/v6/phonemod-v6.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v6) · [Source](https://github.com/Leering/PandaMart/archive/refs/tags/v6.zip)

**v5.2.1** · [Full install ZIP](https://github.com/Leering/PandaMart/releases/download/v5.2.1/PandaMart-v5.2.1.zip) · [DLL update](https://github.com/Leering/PandaMart/releases/download/v5.2.1/phonemod-v5.2.1.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v5.2.1) · [Source](https://github.com/Leering/PandaMart/archive/refs/tags/v5.2.1.zip)

**v5.1** · [Full install ZIP](https://github.com/Leering/PandaMart/releases/download/v5.1/PandaMart-v5.1.zip) · [DLL update](https://github.com/Leering/PandaMart/releases/download/v5.1/phonemod-v5.1.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v5.1) · [Source](https://github.com/Leering/PandaMart/archive/refs/tags/v5.1.zip)

**v5** · [Full install ZIP](https://github.com/Leering/PandaMart/releases/download/v5/PandaMart-v5.zip) · [DLL update](https://github.com/Leering/PandaMart/releases/download/v5/phonemod-v5.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v5) · [Source](https://github.com/Leering/PandaMart/archive/refs/tags/v5.zip)

**v4.1** · [Full install ZIP](https://github.com/Leering/PandaMart/releases/download/v4.1/PandaMart-v4.1.zip) · [DLL update](https://github.com/Leering/PandaMart/releases/download/v4.1/phonemod-v4.1.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v4.1) · [Source](https://github.com/Leering/PandaMart/archive/refs/tags/v4.1.zip)

[Download v4](https://github.com/Leering/PandaMart/releases/tag/v4) · [Download v3.2](https://github.com/Leering/PandaMart/archive/refs/tags/v3.2.zip) · [Download v3.1](https://github.com/Leering/PandaMart/archive/refs/tags/v3.1.zip) · [Download v3](https://github.com/Leering/PandaMart/archive/refs/tags/v3.zip)

- **Workouts** — Press **F** or **Y** at your kettlebell and follow the prompts. Restart the game first if an older version left you stuck.
- **Boat delivery** — Request near clear water and follow the marker. PandaMart checks nearby water if ScooterBros leaves your boat on land.
- **Property access** — Hold **Y** or **F** at the Pegassi Penthouse terrace doors to return inside. RASPUTIN's vacation home has a garage and an optional wardrobe.
- **Payments** — Before you unlock BuckMe, only spendable cash counts. PandaMart supports balances up to $1,000,000,000 in BuckMe. Keep `phonemod-saves` with your game saves to preserve balances above $400,000.
- **Registration** — If a purchased car still shows as stolen, request it in **My Vehicles** and stay beside it for a few seconds. Each shop decides which models it accepts.

## Download checksums

| File | SHA-256 |
| --- | --- |
| `phonemod-v7.dll` | `2dda7a576a01f6ebc6d6a8033e99b91cdeb9d4291b9da9aa64f0d69bb4f130de` |
| `PandaMart-v7.zip` | `ebece03e31904485d524ae5d978cad95c4f8ef0bfaa577a9b03cece9c2a8f4f5` |
| `PandaMart-v7-build-assets.zip` | `b4c8706e74602c1e10aeb0678d12ab43427298d6ac0a146dcbd3ce4c6abf07c7` |

[SHA256SUMS.txt](PandaMartDLL/SHA256SUMS.txt) lists the files inside the full ZIP.

## Source and licences

[Browse the v7 source](https://github.com/Leering/PandaMart/tree/v7) or [download the source ZIP](https://github.com/Leering/PandaMart/archive/refs/tags/v7.zip), including build scripts and shaders. To rebuild the DLL with all 662 furniture photos, also download the [build assets](https://github.com/Leering/PandaMart/releases/download/v7/PandaMart-v7-build-assets.zip) and follow the [rebuild instructions](PandaMartDLL/README.txt). Players can skip the build assets.

- Leering holds the 2026 copyright on PandaMart's own files and licenses them under the MIT licence.
- VODKA, larp and VIctory use GPL-3.0-or-later. The combined work is covered by the GPL.
- Thanks to the contributors behind the [language catalogs](https://github.com/Leering/PandaMart/pull/1), [ViceHook startup](https://github.com/Leering/PandaMart/pull/2), [PengVIn source support](https://github.com/Leering/PandaMart/pull/11) and [BuckMe business payments](https://github.com/Leering/PandaMart/pull/14).
- The wardrobe interface draws on [VISE](https://github.com/letilav0/VISE) and its catalog derives from [Kerosene](https://github.com/ACDevkit/Kerosene).
- See the [full credits and licence notices](PandaMartDLL/NOTICE.txt).
