PandaMart v6.5
Windows, offline story mode only
Tested on stock VODKA with game build 1794606036 and VISE 0.6.0

New players

1. Close the game and back up your saves. Use stock VODKA with Native
   mods enabled. Keep the old ready-to-run PandaMart edition separate.
   That edition already includes the mod.
2. Extract PandaMart-v6.5.zip. Copy its mods folder into the folder
   containing vodka.exe. Merge the folders if prompted.
3. Enable phonemod-v6.5.dll in VODKA's Mods tab. Start story mode,
   open the phone, highlight PandaMart and press A.

You supply the game and VODKA. For a separate Pandakea phone icon,
install VISE separately. Without VISE you can open PandaMart with Y
on the phone home screen and use Edit furniture at a supported home.

Updating PandaMart

1. Close the game. Back up your game saves, phonemod-saves and
   mods\pandamart.ini. Leave the matching saves in place.
2. Move older PandaMart plugins such as phonemod*.dll and phonemod.asi
   out of your mods folders. Leave other mods alone.
3. Extract PandaMart-v6.5.zip and merge its mods folder beside
   vodka.exe. Replace catalog files. Skip pandamart.ini to keep your
   prices. Missing settings use the new defaults.
4. Enable just one PandaMart version. Two copies can hide map markers
   and interfere with the phone.

Check these paths in the folder containing vodka.exe.

    mods\phonemod-v6.5.dll
    mods\pandamart.ini
    mods\catalog\

The full ZIP includes 266 external photos. This adds 32 pet portraits
and one PandaMed picture to the v6 catalog. Some pets still have no
portrait. Use the DLL alone if you already have the v6.5 catalog.
All 662 Pandakea furniture photos are in the DLL.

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

PandaMed Platinum

Under Homes, select a property you own and choose Make it your main
home. Open Guards, then Medical cover. Platinum costs $500,000 once by
default. New damage while on foot at 35% health or less can dispatch
four armed medics. They attempt to take you home by helicopter or
armored vehicle. Dispatch resets after 90 seconds. Blocked routes
or an active ride can prevent extraction.

Prices and language

Close the game before editing settings. Copy entries from the new
mods\pandamart.ini into the matching sections of your file. Furniture
prices are under [furniture]. To change the one-time medical price,
edit this entry.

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
on some turns. Choose Go ashore for the Dalton Island jetties.

Troubleshooting

- If an app is missing, check that only one PandaMart DLL is enabled.
  With VISE, check the grid page it assigns. Remove any old
  LARP_SHOP_PHONE_GRIDAPP=0 setting from mods\phonemod.ini.
- Standalone ViceHook is optional. We tested ACDevkit ViceHook 0.3.5.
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
source at https://github.com/Leering/PandaMart/tree/v6.5
Check downloads against the SHA-256 digests on the release page.
https://github.com/Leering/PandaMart/releases/tag/v6.5

To rebuild the Windows DLL with all furniture photos, install Rust via
rustup, Visual Studio Build Tools with the x64 C++ workload and the
Windows SDK. Extract source.zip. In the folder containing the root
Cargo.toml, extract PandaMart-v6.5-build-assets.zip so you have
build-assets\pandakea\manifest.csv and 00.png through 661.png.
Open PowerShell there and run

    $env:PANDAKEA_PHOTOS = (Resolve-Path .\build-assets\pandakea).Path
    cargo build --locked --release -p phonemod

The result is target\release\phonemod.dll. Keep only one copy of the
mod enabled. The Linux workspace is experimental and has not been
verified in a Linux game session.
