PandaMart v7
Windows, offline story mode only
For stock VODKA with game build 1794606036

New players

Use your own game and VODKA. Keep the old ready-to-run PandaMart
edition separate. That edition already includes the mod. On NVIDIA
systems, stock VODKA checks its driver profile at startup and writes
the shader heap setting if needed.

1. Close the game and back up your saves.
2. Enable Native mods in VODKA.
3. Extract PandaMart-v7.zip.
4. Copy its mods folder into the folder containing vodka.exe.
   Merge the folders if prompted.
5. Enable phonemod-v7.dll in VODKA's Mods tab.
6. Start story mode and open the phone.
7. Highlight PandaMart and press A.

For a separate Pandakea phone icon, install VISE separately.
Without VISE, press Y on the phone home screen to open PandaMart.
Choose Edit furniture at a supported home to open the catalog.

Updating PandaMart

1. Close the game. Back up your game saves, phonemod-saves and
   mods\pandamart.ini. Leave the matching saves in place.
2. Move older PandaMart plugins such as phonemod*.dll and phonemod.asi
   out of your mods folders. Leave other mods alone.
3. If you have the full v6.5 through v6.8 catalog, copy just
   phonemod-v7.dll into mods beside vodka.exe.
   Otherwise, extract PandaMart-v7.zip and merge its mods folder
   beside vodka.exe. Replace the catalog files. Skip pandamart.ini
   to keep your settings. Missing prices use the new defaults.
4. Enable only phonemod-v7.dll for PandaMart. Two copies can hide
   map markers and interfere with the phone.

Check these paths in the folder containing vodka.exe.

    mods\phonemod-v7.dll
    mods\pandamart.ini
    mods\catalog\

The full ZIP includes the same 266 external photos as v6.5, including
32 pet portraits and one PandaMed picture. Some pets have no portrait.
The DLL contains all 662 Pandakea furniture photos.

Changes in v7

The captain is in charge of the ship. Your legs report to you.

On equipped decks, the game handles walking, sprinting and turning.
The floor travels with you. The lift waits for your footing to settle
before moving. The captain checks the depth below and ahead before
coasting between waves. If the moving floors are unavailable, the
previous walking controls stay on. Reaching a wall or the edge
of a mapped walkway can also switch you back for the rest of that
boarding.

Included from v6.8

The hull, decks and crew move together more smoothly when the game
skips an update. If the ship stalls while you are far from the helm,
the captain can resume the trip after checking for clear water.

Included from v6.7

Your itinerary is your business. PandaMart removes all six known
tracker types from vehicles you buy. That includes boats and
aircraft from your hangar.

You can collect cash from the Panda Key vault with an empty BuckMe
account. If a receipt goes missing, PandaMart checks the deposit
before settling the payout. Couriers now turn around before walking
out of the vault.

Phone and furniture

Use the D-pad to move, A to choose and B to go back. Switch PandaMart
tabs with LB and RB. Press B or Backspace to dismiss a floating hint.
In the full list, choose Close at the top with A or Enter.

Visit a home you own. Open Pandakea, choose a department and an item,
then select Preview in room. Or select Edit furniture on the home's
PandaMart page and use Y or F to open the catalog.

    Move                 Left stick or WASD
    Look                 Right stick or mouse
    Rotate               LB and RB or Tab and Q
    Turn 15 degrees      D-pad left/right or left/right arrows
    Adjust height        D-pad up/down or up/down arrows when offered
    Buy and place        A or Enter
    Cancel preview       B or Backspace

You pay when you confirm placement. Use My furniture to move or store
supported items and upgrades. Retrieve a stored item for free. A reset
returns purchased furniture to storage. Save your game to keep changes.
Only selected original furnishings can be hidden and restored.

Services

Open the Services tab for Private transport, Medical cover and Arms
dealer. Choose Private transport to request a driver or helicopter.

PandaMed Platinum

1. Under Homes, select a property you own.
2. Choose Make it your main home.
3. Under Services, open Medical cover.
4. Select PandaMed Platinum. The default price is $500,000 once.

New damage while on foot at 35% health or less can dispatch six
armed medics. They attempt to take you home by helicopter or armored
truck. If a prompt asks you to meet the truck outside, leave the
building. You have 45 seconds from ground dispatch to board.
If the truck drops you at your front door, stay there for a few
seconds to go inside. Walk away to stay outdoors.

Blocked routes or an active ride can prevent extraction. Dispatch
resets after 90 seconds. Your wanted level can stay active at home.

Arms dealer

1. On foot, stand near a road.
2. Under Services, open Arms dealer and choose Call dealer.
3. If the truck parks, walk up to the driver's window.
4. Follow the prompt to browse. Press A to review an order or B to
   go back.

The truck can fail to reach the curb. If it cannot stop, try another
street. Check your inventory and balance before repeating an order.

Prices and language

Close the game before editing settings. Copy entries from the new
mods\pandamart.ini into the matching sections of your file. Furniture
prices are under [furniture]. For dealer prices, copy the [dealer]
section from the v7 ZIP. Each price covers one order. Use 0 for a
free order or default to restore its price.

To change the one-time medical price, edit this entry.

    [insurance]
    pandamed_platinum = 500000

The phone follows the game or system language. To pick a language,
add a line such as LARP_PANDAMART_LANG=es-MX to mods\phonemod.ini
and restart. Use auto to follow the game again. See I18N.md in
source.zip for all 13 language tags. Some text remains in English.

Saves and BuckMe

Keep phonemod-saves with its matching game save. Back up both state
and lot files, especially for BuckMe balances over $400,000. The mod
supports up to $1,000,000,000 in BuckMe. Before unlocking BuckMe,
only spendable wallet cash counts. If a payment is uncertain, check
your balance and purchase status before trying again.

If migrating from the built-in edition, also back up 7952987A\larp-mod
in VODKA's data folder. A slot without a DLL record can import matching
built-in files. The next game save writes to phonemod-saves. Keep the
two installations separate after that.

Cruise ship beta

Back up your save before buying. No refunds. Some interiors, textures
and routes are unfinished. Expect gaps, dark rooms and uneven movement
on some turns. Sailing can briefly pause near the pool.
Choose Go ashore for the Dalton Island jetties.

To keep the previous walking controls, add this line to
mods\phonemod.ini beside the DLL and restart the game.
PHONEMOD_CRUISE_NATIVE_WALK=0

Troubleshooting

- If an app is missing, check that only one PandaMart DLL is enabled.
  With VISE, check the grid page it assigns. Remove any old
  LARP_SHOP_PHONE_GRIDAPP=0 setting from mods\phonemod.ini.
- Standalone ViceHook is optional. PandaMart v6.5 used ACDevkit
  ViceHook 0.3.5 in testing.
  If a startup warning names ViceHook, save the log, close the game
  and disable the standalone copy shown in the warning. Keep VISE's
  own bridge in place. A successful session with the standalone host
  logs "ViceHook: first PandaMart update completed" in phonemod.log.
- If businesses stay unavailable, look for "business: off" in
  phonemod.log. Restart with only PandaMart enabled to check for a
  conflict. Keep your save.
- In VODKA, open Settings, then Game & Paths. Check the Data Directory
  for phonemod.log and phonemod-saves. The mod uses LARP_DATA_DIR if
  set, otherwise the DLL folder. PHONEMOD_LOG can change the log path.
  Copy logs before restarting. Include vise.log from the same launch
  if applicable. Remove personal details before sharing.

Source, licences and checksums

Players only need the mods folder. The full ZIP also includes
source.zip, NOTICE.txt, licence files and SHA256SUMS.txt. Browse the
source at https://github.com/Leering/PandaMart/tree/v7
Check downloads against the SHA-256 digests on the release page.
https://github.com/Leering/PandaMart/releases/tag/v7

To rebuild the Windows DLL with all furniture photos, install Rust via
rustup, Visual Studio Build Tools with the x64 C++ workload and the
Windows SDK. Extract source.zip. In the folder containing the root
Cargo.toml, extract PandaMart-v7-build-assets.zip so you have
build-assets\pandakea\manifest.csv and 00.png through 661.png.
Open PowerShell there and run

    $env:PANDAKEA_PHOTOS = (Resolve-Path .\build-assets\pandakea).Path
    cargo build --locked --release -p phonemod

The result is target\release\phonemod.dll. Keep only one copy of the
mod enabled. The Linux workspace is experimental and has not been
verified in a Linux game session.
