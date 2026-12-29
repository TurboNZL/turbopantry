# The native side

Why and in which order: [docs/development/NATIVE_PLAN.md](../docs/development/NATIVE_PLAN.md).

| Folder | What |
|---|---|
| `core/` | The rules, in Rust. No network, no disk, no clock |
| `screens/` | The format of a screen as data, between the core and what draws it. A copy of the engine's module `screens`: change it there. `screens.json` beside it holds what is this app's own: its icons |
| `jni/` | The core for Kotlin |
| `android/` | The Compose app. `get-kit.sh` fetches the design kit, which is not kept here; `icons.mjs` writes the icons |
| `test/` | The core against the real server: `cargo build --example ask && node --test test/live.test.mjs` |
| `vectors/` | Questions and answers: `[function, arguments, answer]`, one a line |

**Changing a rule in `packages/shared`:** write the answers again with `UPDATE_VECTORS=1 pnpm --filter @turbopantry/shared --filter @turbopantry/web test`, look at what changed, then make the Rust agree (`cargo test` here). CI checks both sides.

**A new screen or part:** in `core/src/screens.rs` (what is on it) and `core/src/app.rs` (what using it does). `WRITE=1 cargo test` writes the names into `Kinds.kt`; a part the painter cannot draw does not compile. `node scripts/screens-gate.mjs` fails when the copy was edited or the painter has words of its own: those come from the core (`hello` in `app.rs`).

**The app** is built by GitHub Actions only (`native-app.yml`, on `claude/**` branches), which also uses it on an emulator. It has the id `turbonzl.turbopantry.android` and stands beside the released one. Try-outs go on TurboNZL/turboui's releases, never on this repository's.

## In a browser (try-out)
`web/` is the same core drawn by the engine's egui painter (`egui-kit`, `egui-paint`), with the real server running inside the page on a database in memory and made-up food. It is not the released web app and replaces nothing: dark only, no pasting. Build: `cd web/page && npm install`, then `node web/build.mjs` gives `web/dist/turbopantry-web.html`. `node web/icons.mjs <lucide-react>` remakes its icons after `screens.json` gets a new one.
