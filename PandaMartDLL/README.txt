PandaMart v4.1 | Boat deliveries and workouts
VODKA 0.7.0 and game build 1794606036
Offline story mode only

Enable only one PandaMart DLL. Running two versions at once can hide
map icons. If the icons are missing, check the Mods tab first.

New players

1. Close the game and back up your saves. Enable Native mods in stock
   VODKA.
2. Unzip PandaMart-v4.1.zip. Copy its mods folder into the folder
   containing vodka.exe. Merge the folders if asked.
3. Start story mode and open your phone. Select PandaMart and press A
   or press Y on the phone home screen.

Updating PandaMart

1. Close the game. Back up your game saves, phonemod-saves and
   pandamart.ini. Keep the saves in place.
2. Move old PandaMart plugins (phonemod*.dll or phonemod.asi) out of
   your mods folders. Leave other mods alone.
3. Have v4 or v3.2 with the full catalog and your settings? Copy
   phonemod-v4.1.dll into the mods folder beside vodka.exe.
   For an older or incomplete install, unzip PandaMart-v4.1.zip and merge
   its mods folder instead. Replace old catalog photos. Choose Skip for
   pandamart.ini to keep your settings.
4. Enable just one PandaMart plugin. Check for these three items
   beside vodka.exe, then start story mode.

    mods\phonemod-v4.1.dll
    mods\pandamart.ini
    mods\catalog\

Keep all 204 photos in catalog. If you have the old ready-to-run
edition, use a separate stock VODKA installation for the DLL.

New in v4.1

At a purchased kettlebell, press F or Y to start the game's workout.
Follow the prompts to lift and put the weight down. If you got stuck
on an older version, restart the game before trying again.

To request a boat, stand near clear water and use My Vehicles. If
ScooterBros leaves your boat on land, PandaMart looks for a
safe spot in the water nearby. Follow the marker to the boat. You
stay on shore. If there's no clear spot, try again near a marina.

PandaMart checks wallet funds before BuckMe is unlocked. A displayed
bank balance alone does not make those funds spendable.

Local guards also check ownership near entrances and driveways.
Police and mission characters keep their normal behavior.

Included from v4

A held direction moves one tab or category. Hold up or down to scroll
the listing pages. PandaMart filters stick drift and duplicate input
while its phone menu is open.

Owners can walk between the hall and garage at RASPUTIN's vacation
home. If you bought the wardrobe, hold Y or F beside it to browse
clothing your character owns. Press A to wear an item or B to cancel.

If you load on the Pegassi Penthouse terrace, hold Y or F by the
doors to return inside. Use Leave to reach the street.

Local guards recognize owners at Watson Bay House and more purchased
locations. Their usual behavior returns when either of you leaves.
Police and mission characters keep their normal behavior.

PandaMart retries missing markers if the game clears them.

Included from v3.2

PandaMart registers your purchases in the garage. If a vehicle you
bought earlier still shows as stolen, request it in My Vehicles and
stay beside it for a few seconds. You do not need to buy it again.

PandaMart checks that the vehicle and its serial match your purchase
before clearing the advanced tracker that can block customization.
Street vehicles and other types of tracker stay unchanged. The shop
still decides which models it can customize.

Open the full map to see properties for sale. Nearby places you own
also appear on the radar. A parking bay you choose stays marked.

Included from v3.1

PandaMart can deposit up to a $1,000,000,000 balance in your existing
BuckMe account. The limit applies to BuckMe alone. Your wallet and other
accounts keep their own limits. If BuckMe fills up, collect the rest of
your business takings after spending some money. The game's own banking
screens and other mods may still enforce their original limits.

Find RASPUTIN's vacation home under Homes. The pool house in Belville
costs $475,000 by default. Use Customize for the weights, wardrobe,
decor and housekeeper. Make it your main home to use the stash.
Keep phonemod-saves together with the matching game save. It holds the
deed and lets PandaMart restore your BuckMe balance when the game
resets it to $400,000 on load. Without that file, money above $400,000
may be lost on reload.

The map shows homes, businesses and Empire operations. You can see
properties before buying them. Buyer locations appear while you carry
a delivery.

Phone and property compatibility

PandaMart keeps its selectable phone icon. When it detects vise_core.dll
at startup, it leaves five shared phone functions available to VISE.
The icon follows its grid position when another app takes a slot.

At Palmer Fishing Dock, local La Polilla Negra members treat the owner
as friendly while nearby. Leaving the property restores their usual
behavior. This applies to existing owners without another purchase.
Police and mission characters are excluded.

The shared phone mode was tested on stock VODKA. Running both mods
together still needs confirmation. If you use VISE, see the notes below.

Check an older phonemod.ini for LARP_SHOP=0 or PHONEMOD_PHONE_SCREEN=0
if the phone app does not appear.

Check the icon

Open your phone. Use the D-pad to select PandaMart and press A. Close
the phone and try again. Remove any old LARP_SHOP_PHONE_GRIDAPP=0 line
from mods\phonemod.ini before testing.

VISE

If VISE loads late, add PHONEMOD_VISE=1 to mods\phonemod.ini to select
the shared phone mode at startup. Create the file if needed. Leave the
optional VISE native tracer off when using this mode. It needs the same
script events. Remove the line to return to automatic detection.

Check for "native app via script events" in phonemod.log and
"game ui phone: ready" in vise.log. If either app fails, save both
logs from the same launch before restarting. Include your VODKA
and VISE versions.

Where to find phonemod.log

In the VODKA launcher, open Settings, then Game & Paths. Open the
folder listed under Data Directory. Copy phonemod.log before the
next launch. A direct launch without LARP_DATA_DIR puts the log
beside the DLL. PHONEMOD_LOG overrides both paths.

If the DLL loads but the phone app is missing

PandaMart runs through VODKA Native mods. It needs neither VISE nor
ViceHook. Look in the current launch's phonemod.log for PLAYER_PED_ID
and "not detoured" on the same line. That warning means the phone app
could not start. It does not identify the other mod on its own.

If you have VISE and a separate mods\ViceHook.dll, close the game.
For a test, disable only that standalone copy in VODKA's Mods tab.
Keep VISE's own compatibility DLL in place. Other mods may depend on
the standalone copy. Keep track of the setting so you can restore it.

Start story mode again. Check the new phonemod.log for "shop probe: on"
and "world: began". Open the phone and press Y. Check that your other
mods still work. If the app is still missing, try PandaMart as the only
native mod on a separate stock VODKA install.

VISE added its own bridge in 0.5.0. Version 0.5.2 can defer to a
standalone copy that was already running. See the release notes at
https://github.com/letilav0/VISE/releases/tag/v0.5.0
https://github.com/letilav0/VISE/releases/tag/v0.5.2

Switching from the older PandaMart edition
Use a separate stock VODKA installation. Keep your original files as a
backup. The older executable already contains the mod and intercepts both
stick clicks. Loading this DLL there can run the mod twice.

The DLL does not change driver settings. No driver files are supplied.
Press L3 and R3 together for the game's Focus action. F10 opens settings.

You can also open PandaMart with Y on the phone home screen.
Use the D-pad to move, A to choose and B to go back.

Vehicle delivery

PandaMart checks for a free space in a garage you own before you pay.
If you already paid for a missing vehicle, avoid buying it again. Compare
the Owned count on the PandaMart listing with My Vehicles under Garage.
If they disagree, save a screenshot of each screen for a bug report.
This update does not move old orders into new garages.

If your Coquette D10 arrives without wheels and a front bumper, stay near
it for a few seconds. The DLL applies a factory setup to your car only
when it matches the known missing parts. The paint and plate can change.

Private transport

Set a waypoint before calling. Choose Vehicles, then Private transport.
Only one trip can be active. Both rides are free in this build. Reopen the
service to cancel.

Chauffeur
Stand on foot near a road. Choose a destination at least 50 m away. Traffic
can delay the car. Walk up to the stopped car and hold Y at the prompt.
The driver uses a road near your marker. A blocked street can end a ride early.

Helicopter pickup
Call from open ground. Set a marker at least 100 m away. Wait until the
helicopter lands. Hold Y within 15 m to board. The pilot needs a clear area
at both ends. If there is no clear landing site near the waypoint, the
pilot can return to the pickup point. Stay clear of the rotor when boarding.

Valet
Open an owned car's listing and choose Call valet. Check the selection in
My Vehicles. For two cars of the same model, choose the right one yourself.
Check your remaining credits or any fee. Choose Request to confirm delivery.

Pegassi Penthouse
Open Customize at your penthouse and hire the butler. The default one-time
price is $50,000. Find him in the gym and hold Y at the prompt for a meal,
cleanup, restored health and stamina, and a report on uncollected income.

Cruise ship
Book a voyage with the captain. Use the left stick to walk near the center
of the upper deck while underway. The sailing model has a limited walking
area. The full ship and its detailed rooms stay at the port.
To use the previous behavior in the DLL,
put LARP_CRUISE_WALK=0 on its own line in phonemod.ini beside the DLL.

Vice Dock parking lot
The first 50 bays cost $1,500,000. Another 50 cost $1,000,000. Prices are
configurable. The lot accepts street vehicles. Owned cars stay in My Vehicles.
Open the lot's vehicle list to sort by bay, model or plate. On Search, press
left or right to choose a character, A to add it and B to erase it. Select
a vehicle to mark its bay. Use the shoulder buttons to move through the list.

Your saves

Back up the game save and PandaMart files together before switching versions.
The built-in version uses 7952987A\larp-mod in the loader's data folder.
The DLL uses phonemod-saves under LARP_DATA_DIR when set. Otherwise it writes
beside the DLL. The first time you open a slot without a DLL record, the DLL
can read the built-in state. A normal game save writes the DLL record.
An existing DLL record takes priority. The two versions do not sync later
changes. Keep both the state and lot files for each slot.

The full ZIP includes source.zip for this build. You can also browse it at
https://github.com/Leering/PandaMart/tree/v4.1

See NOTICE.txt and the license files for credits. You supply the game
and stock VODKA.
