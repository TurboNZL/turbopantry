# TurboPantry native plan

Written 2026-12-25 from the code at `422db86`. It follows TurboMusic's plan of the same name and "Native apps: build it once" in turboengine's `CLAUDE.md`. What is built is said at each step. Update this file when a step lands or a decision changes, and keep the checklist honest.

**The goal:** a feature is built once, in the core, and appears on the phone and in the browser. Nobody has to remind a session about parity.

## Decided
| Topic | Decision | By |
|---|---|---|
| Phone | A native Compose app on turboengine's `compose-kit` | Owner, 2026-12-25 |
| Browser | Stays | Owner, for all apps |
| Logic | One Rust core decides, each platform only draws | Owner, for all apps |
| Server | Today's Node server stays, with the same API and the same database | Limit of this round |
| Styles | The six built-in ones, dark first | Owner, for all apps |
| Cost | Free to run. No rented servers, no paid API | Owner |
| Selling | Maybe later. Keep it possible | Owner |
| App id and key | `turbonzl.turbopantry.android` and the TurboSuite key, from try-out 2 on. The old app has another id, so both can be installed | Owner, 2026-12-26 |
| 3D kitchen and shop map | Both are wanted. The owner has built their kitchen, which must be kept; making the shop map is too hard today | Owner, 2026-12-26 |

## The new design (2026-12-26)
The owner found the try-out "so complex": it should replace Osta and AnyList, "with the additional functionality of not actually needing to check your pantry most of the time". What the native app does since then, instead of copying the old pages:

| | |
|---|---|
| **Three places** | Shop (opens first), Cook, Kitchen. Settings is a key in the bar |
| **The kitchen fills itself** | From what is ticked off and cooked. Got it, Running low or Out. Amounts only for things somebody chose to count |
| **Guesses** | They change with time, always read as "probably" (a ring instead of a dot) and never take the place of what a person said. Buying something again starts it afresh |
| **A recipe onto the list** | "Need" and "You probably have"; one tap moves a line across, and that counts as saying so |
| **After cooking** | Nothing is asked. What was probably used up is marked, with Undo; what is counted goes down exactly |
| **Shopping** | Ticked things wait in the trolley until Done shopping. A shop without a connection is kept on the phone and sent later, once |
| **A shop's order** | Learned from the order things are ticked off. By hand stays possible |
| **One description for all platforms** | (Owner's rule, 2026-12-27.) `native/screens` is the engine's module `screens`, not ours to change. Every page, section and key has a name in `pages.rs`; each platform's layout there places every name or leaves it out with a reason, and `FEATURES` lists what the app can do and what a platform misses, with why. A test fails when something is forgotten. Words a painter says by itself, the look to start with, message times and reconnect times come from the core (`hello` and the deeds in `app.rs`) |
| **The first screen** | The kit's `ConnectPage`: one sentence, one button, and the looks going by until one is chosen; the app opens in the look they came in with. The core gives each failure as one plain sentence, one button and a folded detail (`Shut` in `app.rs`); a test keeps words such as token and Cloudflare out of what everybody sees. A code scanned there connects at once, one that was sent from elsewhere is asked about first. On the web, Pair a device is the first thing under Settings > Server and shows the code with one press (on the branch; reaches people with the next release) |
| **Away from home** | (Owner's idea, 2026-12-26.) Under "Where are you?". A list of its own, only on this phone, with one tap to end it. What is bought or cooked there reaches neither the kitchen nor the list nor what is learned at home. It asks once whether anyone is still at home; if nobody is, the days away do not count in the guesses, on this phone. It never ends by itself: on the day given, or after a week, it asks. Coming home it asks what came along, and nothing does unless ticked. Rules: `away.rs`, `native/vectors/away.json`. Needs nothing from the server. Not shared: two people away together have two lists, and other phones keep guessing |
| **By voice** | (Owner's yes, 2026-12-28.) TurboSuite listens and speaks; the app runs the command (`native/core/src/voice.rs`, `Voice.kt`). Add, take off ("we're out of milk" also marks it as out), "do we have…", what is on the list, what is probably running out, find a recipe. Fresh data is fetched first. Something is said to be done only when the server has it; a near match is asked about, never picked; guesses say "probably". Without a server it reads what the phone has and says so, and changes nothing. Only TurboSuite is answered: its package and certificate are checked at every message. TurboPantry knows no expiry dates, so it offers none. |
| **Maps** | The 3D kitchen as the owner built it gets a place in Kitchen; the shop map draws itself from the learned order. Built (`native/core/src/map.rs`, try-out 3) |

**The rules** (`kitchen.rs`, `walk.rs`; questions and answers in `native/vectors/{kitchen,walk}.json`, written by hand because they began here):
- How long something lasts is the middle of the last six gaps between shops. No guess before it was bought three times or when the gaps have no pattern: then it only says when it was bought. After three times its usual time it says nothing any more, because it is probably no longer bought.
- An order is learned in two steps: the parts of the shop, whole, then the groups inside each part. The last eight trips count, one vote each. A hand-made order takes two trips to change.
- A trip teaches nothing when it has fewer than four ticks or three groups, took under two minutes, or when most ticks came within six seconds of each other (at the till, at home).
- Where the order comes from is behind `walk::plan` (usual, by hand, learned), so another source can be added without touching a screen. No open database of supermarket floor plans was found, and no supermarket's service is read.
- Cooking only marks what is bought to be used at once: meat, fish, salad, cream (out), milk and eggs (low).

**The server** keeps facts and works out nothing (`packages/server/src/kitchen.ts`, `pair.ts`): when things were bought, what was said, the ticks of a trip. Only additions, and the database is copied to `turbopantry.db.before-<number>` first. **Released on 2026-12-26, with the owner's yes.**

**Known gaps:** the trolley is on one phone; somebody else in the house sees the lines until Done shopping. Adding to the list still needs a connection.

## What TurboPantry does today
Four pages and a server. From reading the code, not from using every screen.

- **Shopping.** One shared list. Typing `750 ch` finds chicken and asks for 750 g. Tapping a line crosses it off and puts it in the pantry; the bin removes it without doing so. Lines are grouped by shop group, in the order of the chosen store. "Add from pantry" browses everything that is kept.
- **Pantry.** Every item with an amount, plus and minus, "mark as out" with Undo for 10 seconds, and a button that puts it on the list. Items running low are offered at the top.
- **Recipes.** Imported from websites, Osta, Instagram or pasted text, or written by hand. Amounts scale with the servings and can be shown in metric. The page says how many ingredients are in the house, adds the shortfall to the list, starts timers from the method, and has a full-screen cooking view. "I cooked this" takes the used amounts out of the pantry.
- **Settings.** Appearance, Items (every detail of an item), Duplicates, Stores (group order and a map), Kitchen (a floor plan), Server (sign-in, pairing, Instagram, updates), Guides.
- **Live.** Every change reaches the other devices over one open stream (`/api/events`).
- **Easy mode:** larger controls and fewer choices, for the whole app.

The Android app is that web page in a window, plus the share sheet, notifications, picture in picture and its own updater.

## The parts
```
        turbopantry core (Rust)
   rules  ·  state  ·  screens
      |                   |
  Compose app        browser app            server (Node, today's)
  (phone)            (React today,          recipes, items, list, import,
                      core as WASM later)   accounts, live stream
```

**The core never touches the network, the disk or the clock.** The app hands it what the server said, what was tapped and what time it is. The core answers with the screen to draw and a list of things to do: send this request, keep this, show this message.

| Piece | Holds | Comes from |
|---|---|---|
| `amounts` | Reading and writing amounts, units, converting, scaling | `shared/ingredient.ts`, `shared/units.ts` |
| `method` | Ingredients and times inside a step, amounts in a step | `shared/method.ts` |
| `items` | Names, matching, search, shop groups, duplicates, how things are counted | `shared/items.ts`, `ItemSheet.tsx` |
| `stock` | Recipe against pantry, what cooking uses up, "plenty in stock" | `shared/items.ts`, `CookSheet.tsx` |
| `links` | Which item each recipe line is | `IngredientLinker.tsx` |
| `words` | Durations, clocks, notifications, the pairing code | `timers.ts`, `listAlerts.ts`, `pairCode.ts` |
| `app` | What is loaded, what is open, what a tap does, what to ask the server | The pages |
| `screens` | What is on each screen, in which order, with which words | The pages |

`amounts` depends on nothing. `method`, `items`, `stock` and `links` may use `amounts`, and `stock` and `links` may use `items`. The rules know nothing about `app` or `screens`. Each rules piece has a file of questions and answers written by the TypeScript, so it can be rewritten in another language (Blood, one day) without touching the rest.

**Screens as data** use the format TurboViewer made (`native/screens` there). It is meant to become an engine module; until it is one, TurboPantry has its own copy with only the parts it uses, and says where it differs.

## What stays where
- **On the server:** everything that reaches out to other sites (importing, Osta's page in a headless browser, Instagram), photos, accounts, the update button. The rules only importing needs (`caption.ts`, `duration.ts`, `cupsFromMl`) stay in TypeScript with it.
- **In the browser version:** everything it has. It keeps its React screens until the core draws them.
- **Only on the phone:** share sheet, notifications, picture in picture, the camera for pairing, vibration, the updater.
- **The 3D kitchen and the shop map** are in try-out 3. Building or changing the kitchen itself is still done in the browser.

## Moving without breaking anything
1. The released app and the server stay as they are until the owner has said yes to the native one.
2. The native app talks to today's server through today's API. It sends nothing the web page does not send.
3. It installs beside the old app, as **TurboPantry Try-out** with the id `turbonzl.turbopantry.android`. Test builds go on `TurboNZL/turboui` releases, never on TurboPantry's, because the old app offers the newest release with an APK as its update.
4. After a deliberate change to a rule in `packages/shared`: write the answers again, then make the Rust agree. The build fails until it does.

**Pushing without releasing:** every push to `main` starts `engine-sync`, which can start a release, even when only documents changed. Pushes that should release nothing need `[skip ci]` in the newest commit's message.

## Build order
### Step 1: the rules
For each piece: the TypeScript writes its answers, then the Rust gives the same ones. **Done when** all pieces pass and CI checks both sides.

**State (2026-12-25): built.** `native/core/src/{amounts,method,items,stock,links,words}.rs`; the answers are in `native/vectors`, and `native.yml` checks both sides. Changing a rule on purpose made the check fail, so it does look. Names are sorted for English, as the browser does it there; other languages may differ for some letters.

**Found on the way:** when a recipe has the same thing on two lines, the web's "I cooked this" shows two amounts left, each as if the other line were not there. The core has one line for it. The web page was not changed.

### Step 2: the phone app, daily use
Shopping, Pantry, Recipes, a recipe with timers and "I cooked this", the item sheet, appearance, pairing. **Done when** the owner can shop and cook with it for a week without opening the old app.

**State (2026-12-26): built, waiting for the owner's verdict.** The try-out has everything in this step and most of step 3. The core also has `app` and `screens` (`native/core/src`), and the same screens can later be drawn by the browser.
| Checked how | What |
|---|---|
| `native/test/live.test.mjs` | The core against the real server with a throwaway database: pairing, the list, the pantry, an item, a recipe from writing to cooking, importing pasted text, two phones, a server that goes away, stores, duplicates, devices |
| `native/core/tests/screens.rs` | Every action on every screen is answered; sign-in details go only to the server |
| `native-app.yml` | The built app on an emulator (Android 16), used by tapping, with what happened checked on the server; pictures of every screen and style |

**Not checked by anything:** a real phone, how it feels under a finger, real Cloudflare, the camera, a timer with the screen off, notifications in the background, choosing a photo, importing from a real website, a large pantry.

### Step 3: the phone app, everything else
Importing and writing recipes, linking lines to items, groups, all item settings, duplicates, stores, devices, notifications, cooking in picture in picture, easy mode, the updater. **Done when** every row of the checklist is ticked for the phone. Only then ask the owner about replacing the released app.

**Still to build:** easy mode, cooking in picture in picture, the app's own updates, updating the server, Instagram sign-in, guides, wallpaper, the feedback toolbar. Renaming a recipe group and a store is not in the app yet either. The rest of this step is in the try-out.

**Different from the web page, on purpose:** ingredients are written as text, one on each line, as they were before the web page had two boxes. A change that could not be sent is taken back on the screen, with the reason.

### Step 4: the browser on the same core
One piece at a time, as TurboMusic does with its ratings: first the rules as WASM, then the screens, one page at a time.

### Step 5: the maps
A floor plan part for the kitchen and the shop, drawn by the kit.

A Rust server is not planned. The Node server works, is small in use, and nothing in the native app needs another one.

## The look
TurboMusic's house rules apply (its `docs/development/NATIVE_PLAN.md`, "House rules"). What they mean here:
- **One row for everything.** Pantry, shopping list, "Add from pantry", suggestions, cooking and the item list are the same row with different keys on it.
- **Nothing moves when it is tapped.** Each key keeps its place when an item is out or Undo is on offer.
- **Rare things go in the row's menu** (hold a row). The page keeps only what is used every day.
- **The dock stays:** Recipes, Pantry, Shopping, Settings, with the number of open lines on Shopping.
- **One hand, standing in a shop:** targets of 44 or more, plus and minus instead of typing, Undo instead of "are you sure".

## Keeping it sellable
- **Osta and Instagram** are other people's services, read without an agreement. Before anything is sold they should be separate, removable plugins on the server. Reading a recipe website's own recipe data is a normal thing to do, but copying its text and photos for others is not.
- **No GPL code** in the app, and the licence of anything new is checked. The core's libraries are MIT or Apache 2.0.
- **The updater is one removable piece**, because Google Play forbids it.
- A buyer needs a server today. A version that works on one phone without a server would be the easier thing to sell; the core is built so that this stays possible.

## Parity checklist
**P** phone, **B** browser on the shared core. Tick only what has been **used** there, not what compiles. When a feature is added anywhere, add its row in the same commit.

| Feature | Step | P | B |
|---|---|---|---|
| **Shopping** | | | |
| The list by shop group, amounts with plus and minus | 2 | ☐ | ☐ |
| Cross off into the pantry, with Undo; remove without buying | 2 | ☐ | ☐ |
| Add by typing, with suggestions; new items | 2 | ☐ | ☐ |
| Add from pantry, coloured by stock | 2 | ☐ | ☐ |
| "You have some already": more, out, or leave the count | 2 | ☐ | ☐ |
| Running low offers | 2 | ☐ | ☐ |
| Order of the chosen store | 2 | ☐ | ☐ |
| Shop map | 5 | ☐ | ☐ |
| **Pantry** | | | |
| Items by group, amounts, typed amounts | 2 | ☐ | ☐ |
| Mark as out with Undo; add to the list | 2 | ☐ | ☐ |
| Find or add ("2kg flour"), Have and Out of filters | 2 | ☐ | ☐ |
| Item sheet: name, how it is counted, usual amount, can't run out | 2 | ☐ | ☐ |
| All item settings: group, place, keep at least, other names, grams in a cup | 3 | ☐ | ☐ |
| Duplicates: merge or "these are different" | 3 | ☐ | ☐ |
| 3D kitchen and its editor | 5 | ☐ | ☐ |
| **Recipes** | | | |
| List with photos, search, groups | 2 | ☐ | ☐ |
| Recipe page: servings, metric, hide amounts, ticking, out marks | 2 | ☐ | ☐ |
| Amounts and ingredients inside the method; timers | 2 | ☐ | ☐ |
| Add what is missing to the list | 2 | ☐ | ☐ |
| I cooked this, with Undo and running low | 2 | ☐ | ☐ |
| Full-screen cooking, screen stays on | 2 | ☐ | ☐ |
| Import from a link, from the share sheet, from pasted text | 3 | ☐ | ☐ |
| Write and edit, photo from the phone | 3 | ☐ | ☐ |
| Link lines to items | 3 | ☐ | ☐ |
| Make, rename and delete groups | 3 | ☐ | ☐ |
| **App** | | | |
| Six styles, colours, light and dark | 2 | ☐ | ☐ |
| Pairing by code, link and camera; Cloudflare Access | 2 | ☐ | ☐ |
| Live updates, last copy shown when there is no connection | 2 | ☐ | ☐ |
| Making a code for another device; list and remove devices; your name | 3 | ☐ | ☐ |
| Stores: make, order, delete | 3 | ☐ | ☐ |
| Easy mode | 3 | ☐ | ☐ |
| Notification when someone changes the list | 3 | ☐ | n/a |
| Cooking in picture in picture | 3 | ☐ | n/a |
| The app updates itself | 3 | ☐ | n/a |
| Update the server; Instagram sign-in | 3 | ☐ | ☐ |
| Guides, wallpaper, feedback toolbar | 3 | ☐ | ☐ |

The list was made by reading the code. Before the phone app is called finished, walk through the old one beside it.

## Open questions
Each has a safe answer that is used until the owner says otherwise.

| Question | Used until answered |
|---|---|
| Changing things without a connection? Today a change needs the server | Same as today: the app says it could not save and puts the old value back |
| Does easy mode have to be in the first version the owner uses daily? | No, step 3 |
| Should it work without a server one day, for people who buy it? | Kept possible, not built |
| Osta and Instagram as plugins? | Not before selling is decided |
| Several shopping lists? In the brief, never built | Not added: this is a move, not new features |

## Risks
| Risk | What limits it |
|---|---|
| The core disagrees with the server about a rule | Both sides answer the same question files in CI |
| Two apps to look after | The old one gets fixes only |
| The kit's glass buttons and menus are being reworked | The app uses the kit's parts and never copies them |
| A small feature is lost on the way | The checklist, and the walk beside the old app |

## The simpler take (2026-12-30)
The user approved all three: on the shop page the box to type in is at the bottom, with what is probably needed above it, and a swipe to the left takes a line off; cooking shows one step with only what it uses (a key shows everything), turned by Back/Next or a swipe; the kitchen shows what is out or running low, and the rest is found by typing. Settings is a place in the dock (the owner of the apps' look decided: in every app). The box at the bottom and the swipes are in the Android painter; the browser try-out, on the engine's painter, keeps the box at the top and takes a line off with its menu.

## One page for the kitchen and the list (2026-12-31)
The user chose to combine them. The dock is Shop, Cook, Settings. What is out or low is offered above the box; typing anything says whether it is there, and its "more" key says it is out, low or where it is kept. The 3D kitchen opens from a button beside the map of the shop. There is no page to glance through the whole kitchen any more.

## A list from another app (2026-12-31)
A PDF of a list (AnyList first) is chosen on the phone, or shared to the app. The server reads its text and lines (`packages/server/src/import/list-pdf.ts`), the phone shows what was found, and nothing is saved until confirmed. Not crossed off: on the list. Crossed off: only made known, so typing finds it. Notes are remembered per thing. Needs a server with the `bring` feature. Not in the browser try-out.
