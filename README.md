# PandaMart v3.2
Money buys everything.

PandaMart is a phone app for story mode, offline. It sells vehicles, garages, homes, businesses, a drug empire, yachts, a cruise ship, guards and bribes.

[View the showcase](https://leering.github.io/PandaMart/)

## [Download PandaMart v3.2](https://github.com/Leering/PandaMart/archive/refs/tags/v3.2.zip)

Use stock [VODKA](https://github.com/skuza-oss/vodka) with Native mods enabled. This DLL was tested with VODKA v0.7.0 and game build 1794606036 in offline story mode.

1. Close the game and back up your saves and configuration.
2. If you're upgrading, move `phonemod-v3.1.dll`, `phonemod-v3.dll`, `phonemod-v2.1.dll`, `phonemod-v2.dll` and other PandaMart plugins (`phonemod.dll` or `phonemod.asi`) out of your mods folders. Keep `phonemod-saves` and any custom `pandamart.ini`.
3. Unpack the ZIP. Copy `PandaMartDLL/mods` beside `vodka.exe` and let the folders merge. Choose **Skip** if asked to replace your custom `pandamart.ini`. Keep only `phonemod-v3.2.dll` enabled for PandaMart. Include the `catalog` folder with all 204 photos.
4. Load story mode and open the phone. Select the **PandaMart** icon with the D-pad and press **A**. You can also press **Y** on the home screen.

[Installation and troubleshooting](PandaMartDLL/README.txt) covers older saves and the standalone ViceHook conflict. The old ready-to-run edition already includes PandaMart. Installing the DLL there can load the mod twice.

You need your own game and VODKA installation. The package includes no game, VODKA or NVIDIA binaries. The DLL leaves driver settings alone.

## What changed in v3.2

- **Vehicle registration** now covers new purchases and repairs matching older purchases. If an older car still shows as stolen, request it in **My Vehicles** and stay beside it for a few seconds. No repurchase is needed.
- **Customization** works around the advanced tracker that could block a registered car at the shop. PandaMart checks your purchase and serial before clearing that tracker. Other trackers and street vehicles stay unchanged. Each shop still decides which models it accepts.
- **Map markers** for unowned properties appear only on the full map. Owned properties appear on the minimap when you are nearby.

[Download v3.1](https://github.com/Leering/PandaMart/archive/refs/tags/v3.1.zip) · [Download v3](https://github.com/Leering/PandaMart/archive/refs/tags/v3.zip)

## Included from v3.1

- **BuckMe** now holds up to **$1,000,000,000** for PandaMart transactions. Your wallet and other accounts keep their usual limits. Keep `phonemod-saves` with your game saves. PandaMart uses it to restore balances above $400,000 when the game reloads. The game's own banking screens may still apply their original limits.
- **RASPUTIN's vacation home** is available under Homes for **$475,000** by default. The Belville pool house supports weights, a wardrobe, decor and a housekeeper. Make it your main home to use the stash.
- **Map markers** show all 10 homes, 7 businesses and 5 Empire operations. Buyer locations appear while you carry a delivery.

## Included from v3

**Phone grid.** PandaMart keeps its native icon and follows its position when another app takes a slot. When the DLL detects VISE at startup, it leaves the five shared phone functions available to VISE. We tested opening the native icon twice with the D-pad and A on stock VODKA in shared mode. Running both mods together still needs confirmation.

**Palmer Fishing Dock.** Local La Polilla Negra members treat the owner as friendly at the dock. Leaving restores their usual behavior. Existing owners get the change automatically. Police and mission characters are excluded.

## Using VISE

Leave the grid icon enabled. Remove any old `LARP_SHOP_PHONE_GRIDAPP=0` line in `mods/phonemod.ini`. If VISE loads late, add `PHONEMOD_VISE=1` to that file to select shared mode at startup. Leave the optional VISE native tracer off in this mode.

Look for `native app via script events` in `phonemod.log` and `game ui phone: ready` in `vise.log`. If either phone app fails to open, save both logs from the same launch before restarting. Include your VODKA and VISE versions when reporting the problem.

## Phone display fix included from v2.1

Switching tabs could briefly put a second, upright copy of PandaMart over the phone. The app now keeps the page on the phone while the next tab loads. The backup window still opens if the phone display stops updating.

If you previously added `PHONEMOD_WINDOW` to `phonemod.ini`, remove that line to restore automatic switching. Even `PHONEMOD_WINDOW=0` forces the separate window.

## Vehicle fixes included from v2

- PandaMart checks for a free garage space before charging. It now ignores parking reserved for background vehicles.
- If a delivered Coquette D10 matches the known missing-wheel and front bumper issue, stay nearby for a few seconds. The factory repair can change its paint and plate.

If you already paid for a missing vehicle, check **My Vehicles → Garage** before spending again. Buying a garage does not move an earlier purchase into it.

## Source and licences

[Download the matching source](PandaMartDLL/source.zip) for build `19f1a7a`, including build scripts and shaders. [SHA-256 checksums](PandaMartDLL/SHA256SUMS.txt) cover the packaged files.

- Leering holds the 2026 copyright on PandaMart's own files and licenses them under the MIT licence.
- VODKA, larp and VIctory use GPL-3.0-or-later. The combined work is covered by the GPL.
- See the [full credits and licence notices](PandaMartDLL/NOTICE.txt).
