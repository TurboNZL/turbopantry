# turbo-screens: a screen as data

The core decides what is on a screen, each platform only draws it. This is the format between them; it knows no app and no platform.

**From TurboViewer** (`native/screens`, read at `ffee32a`), which made it and means it to become an engine module. Until it is one, this is TurboPantry's copy, with only the parts TurboPantry uses. Same names for the same things, so the two can be put together again.

| Different here | Why |
|---|---|
| `Window` | The core also decides which page is open, what the dock holds and what Back does |
| `Line` instead of `Row` and `Media` | One row for every list: amount with less and more, icon keys, a colour mark, a tick |
| `Find`, `foot`, `full` on a screen | The search box in the bar, the buttons in reach of a thumb, the cooking view |
| `Step`, `Tile`, `Pick`, `Number`, `Links` as a list | Recipes, and forms |
| `again` | When to ask for the screen once more: a timer, an Undo that runs out |
| Not taken: `Bars`, `Heat`, `Meter`, `Numbers`, `Shelf`, `LookSample`, `TextSample`, `Slider`, `Swatches`, `Media`, `Row` | Nothing here uses them. The kit's own appearance panel is the part `Appearance` |

Using a part sends `{act, of, value, fields}` back; the core answers with deeds, things only the platform can do. The names of all parts, icons and deeds are written into Kotlin by a test (`core/tests/screens.rs`), and the painter's `when` over them has no `else`: **a part it cannot draw does not compile.**
