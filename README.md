# PandaMart v4.1

[**Full install ZIP**](https://github.com/Leering/PandaMart/releases/download/v4.1/PandaMart-v4.1.zip) · [**DLL update**](https://github.com/Leering/PandaMart/releases/download/v4.1/phonemod-v4.1.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v4.1) · [View the showcase](https://leering.github.io/PandaMart/)

PandaMart adds a shopping app to your phone in offline story mode.

## New players

1. Close the game and back up your saves. Use stock [VODKA](https://github.com/skuza-oss/vodka) with **Native mods** enabled.
2. Unzip **`PandaMart-v4.1.zip`** and copy its **`mods` folder** into the folder containing `vodka.exe`. Merge the folders if asked.
3. Start story mode, open your phone and select **PandaMart**. On a controller, press **A** on the icon or **Y** on the phone home screen.

## Updating PandaMart

**Enable only one PandaMart DLL.** If map icons are missing, check the Mods tab for an older version still running.

1. Close the game. Back up your game saves, `phonemod-saves` and `pandamart.ini`. **Keep your saves in place.**
2. Move old PandaMart plugins (`phonemod*.dll` or `phonemod.asi`) out of your mods folders. Leave other mods alone.
3. If your v4 or v3.2 install already has all 204 photos and your settings, copy [`phonemod-v4.1.dll`](https://github.com/Leering/PandaMart/releases/download/v4.1/phonemod-v4.1.dll) into `mods` beside `vodka.exe`. For older versions or missing files, unzip the [full install ZIP](https://github.com/Leering/PandaMart/releases/download/v4.1/PandaMart-v4.1.zip), merge its `mods` folder and replace old catalog photos. Choose **Skip** for `pandamart.ini` to keep your settings.
4. Check that `phonemod-v4.1.dll` is the only PandaMart plugin enabled, then start story mode.

**Using the old ready-to-run edition?** It already includes PandaMart. Use a separate stock VODKA installation for the DLL.

[Installation help and troubleshooting](PandaMartDLL/README.txt) covers older saves, VISE and ViceHook. Tested with VODKA v0.7.0 and game build 1794606036. The full ZIP includes the DLL, configuration and 204 photos. You supply the game and VODKA. The DLL leaves driver settings alone.

## What changed in v4.1

- **Kettlebells** now start the game's workout at home. Press **F** or **Y**, then follow the on-screen prompts to put the weight down. If an older version left you stuck, restart the game before retrying.
- **Boat delivery** checks for a clear stretch of water nearby if ScooterBros leaves a boat on land, including repeat requests for the Yakuruna. Request near the shore and follow the marker. Your character stays where they are.
- **Payments** check the cash you can spend before you unlock BuckMe.
- **Property guards** check ownership near driveways and gates, including Watson Bay. Police and mission characters keep their usual behavior.

## Included from v4

- **Homes and Garages** move one tab or category per press. PandaMart filters stick drift and duplicate keyboard and controller input.
- **RASPUTIN's vacation home** has working garage doors and an interaction prompt at the wardrobe upgrade. Hold **Y** or **F** at the wardrobe to browse clothing you own.
- **Pegassi Penthouse** owners can hold **Y** or **F** by the terrace doors to get back inside, including after loading a save outside.
- **Local guards** at Watson Bay House and other owned locations recognize the owner. They return to their usual behavior when they or the owner leave. Police and mission characters keep their roles.
- **Map markers** can recover after the game clears them. Properties for sale still appear only on the full map.

For bug reports, open **Settings → Game & Paths → Data Directory** in the VODKA launcher. Copy `phonemod.log` from that folder before restarting.

[Download v4](https://github.com/Leering/PandaMart/releases/tag/v4) · [Download v3.2](https://github.com/Leering/PandaMart/archive/refs/tags/v3.2.zip) · [Download v3.1](https://github.com/Leering/PandaMart/archive/refs/tags/v3.1.zip) · [Download v3](https://github.com/Leering/PandaMart/archive/refs/tags/v3.zip)

## Included from v3.2

- **Vehicle registration** now covers new purchases and repairs matching older purchases. If an older car still shows as stolen, request it in **My Vehicles** and stay beside it for a few seconds. No repurchase is needed.
- **Customization** works around the advanced tracker that could block a registered car at the shop. PandaMart checks your purchase and serial before clearing that tracker. Other trackers and street vehicles stay unchanged. Each shop still decides which models it accepts.
- **Map markers** for unowned properties appear only on the full map. Owned properties appear on the minimap when you are nearby.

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

[Browse the source branch](https://github.com/Leering/PandaMart/tree/source) or [download the exact source for v4.1](https://github.com/Leering/PandaMart/archive/refs/tags/v4.1.zip), including build scripts and shaders. [SHA-256 checksums](PandaMartDLL/SHA256SUMS.txt) cover the contents of the full install ZIP.

- Leering holds the 2026 copyright on PandaMart's own files and licenses them under the MIT licence.
- VODKA, larp and VIctory use GPL-3.0-or-later. The combined work is covered by the GPL.
- See the [full credits and licence notices](PandaMartDLL/NOTICE.txt).
