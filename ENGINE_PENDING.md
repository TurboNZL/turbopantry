# Engine changes that need a decision

The engine moved a6406d8 -> b87d5e1. The pin was not moved because of the files below.

## Edited here and changed in the engine (could not be merged by machine; the app's copy was left alone)
- `release-pipeline/.github/workflows/release.yml`
- `release-pipeline/.github/workflows/check.yml`
- `appearance/apps/web/src/lib/appearance.ts`
- `appearance/apps/web/src/components/Layout.tsx`
- `appearance/docs/development/APPEARANCE.md`
- `guides-and-docs/apps/web/src/lib/guides.ts`
- `guides-and-docs/docs/guides/GETTING_STARTED.md`
- `server-install-update/scripts/update.sh`
- `server-install-update/scripts/install-pi.sh`
- `server-install-update/apps/web/src/components/ServerUpdate.tsx`
- `server-install-update/docs/guides/UPDATING.md`
- `layouts/apps/web/src/layouts.css`
- `layouts/apps/web/src/lib/layout.ts`
- `updaters/apps/web/src/lib/native.ts`
- `android-shell/apps/android/app/src/main/AndroidManifest.xml`
- `android-shell/apps/android/app/build.gradle.kts`

## New in the engine, not added (their folder does not exist here, or --add-new was not used)
- `cloudflare-access/apps/android/app/src/main/kotlin/app/turbomusic/android/AccessProxy.kt`
- `logos/scripts/logo/emblems/bars.json`
- `logos/scripts/logo/emblems/box.json`
- `updaters/apps/android/app/src/main/kotlin/app/turbomusic/android/update/AppUpdater.kt`
- `updaters/apps/android/app/src/main/kotlin/app/turbomusic/android/update/Releases.kt`
- `android-shell/apps/android/app/src/main/kotlin/app/turbomusic/android/MainActivity.kt`
- `android-shell/apps/android/app/src/main/kotlin/app/turbomusic/android/TurboMusicBridge.kt`
- `android-shell/apps/android/app/src/main/kotlin/app/turbomusic/android/ServerPrefs.kt`

If this app does these differently on purpose, list them under `syncIgnore` in `.turboengine.json` (`module/file`, `*` allowed) and they stop appearing.

See what changed: `node scripts/engine-diff.mjs . --show` from an engine checkout (or `git diff a6406d8 b87d5e1 -- modules/` in the engine). Merge by hand, then run `engine-sync.mjs --write` again.

TurboPantry adapted many modules on purpose (renamed Android package, per-device tokens, release job only, no Docker; see `.turboengine.json` notes). Decide per module whether to follow the engine, or add `syncIgnore` patterns (`module/file`, `*` allowed) for what stays different, then run `node scripts/engine-sync.mjs . --write` from a turboengine checkout.
