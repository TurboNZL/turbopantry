# The native side

Why and in which order: [docs/development/NATIVE_PLAN.md](../docs/development/NATIVE_PLAN.md).

| Folder | What |
|---|---|
| `core/` | The rules, in Rust. No network, no disk, no clock |
| `vectors/` | Questions and answers: `[function, arguments, answer]`, one a line |

**Changing a rule in `packages/shared`:** write the answers again with `UPDATE_VECTORS=1 pnpm --filter @turbopantry/shared --filter @turbopantry/web test`, look at what changed, then make the Rust agree (`cargo test` here). CI checks both sides.
