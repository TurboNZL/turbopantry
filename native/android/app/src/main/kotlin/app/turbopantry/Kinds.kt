// Written by native/core/tests/screens.rs (WRITE=1 cargo test -p pantry-core --test screens). Do not edit.
@file:Suppress("EnumEntryName")
package app.turbopantry

enum class PartKind { text, switch, choices, pick, number, buttons, field, line, tile, picture, step, map, code, busy, blank, appearance }
enum class Tone { plain, quiet, title, big, strong, warn, bad }
enum class MarkKind { none, good, warn, bad, accent }
enum class SetKind { card, bare, lines, grid }
enum class Spread { chips, pill }
enum class Typing { words, title, number, address, secret, code }
enum class IconName { bookOpen, `package`, shoppingCart, settings, plus, trash2, packageX, undo2, check, pin, pencil, slidersHorizontal, store, listChecks, clock, users, externalLink, folderPlus, link2, chefHat, timer, pause, play, x, ellipsis, packagePlus, packageMinus, equal, arrowUp, arrowDown, copy, scanLine, smartphone, merge, camera, bell, refrigerator, clipboardList, box, map, rotateCw, arrowUpDown, mapPin, house }
enum class Deed { request, listen, hush, keep, say, `open`, copy, scan, photo, alarm, ring, askNotify, notify, leave }
enum class Step { welcome, working, done, failed }
