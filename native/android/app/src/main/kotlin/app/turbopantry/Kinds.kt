// Written by native/core/tests/screens.rs (WRITE=1 cargo test -p pantry-core --test screens). Do not edit.
@file:Suppress("EnumEntryName")
package app.turbopantry

enum class PartKind { text, switch, choices, pick, number, buttons, field, line, tile, picture, step, map, code, busy, blank, appearance }
enum class Tone { plain, quiet, title, big, figure, strong, warn, bad }
enum class MarkKind { none, good, warn, bad, accent }
enum class SetKind { card, bare, lines, grid }
enum class Spread { chips, line, tiles, pill }
enum class Typing { words, title, number, address, secret, code }
enum class IconName { plus, trash2, check, bookOpen, `package`, shoppingCart, settings, packageX, undo2, pin, pencil, slidersHorizontal, store, listChecks, clock, users, externalLink, folderPlus, link2, chefHat, timer, pause, play, x, ellipsis, packagePlus, packageMinus, equal, arrowUp, arrowDown, copy, scanLine, smartphone, merge, camera, bell, refrigerator, clipboardList, box, map, rotateCw, arrowUpDown, mapPin, house }
enum class Deed { request, listen, hush, keep, say, `open`, copy, scan, photo, file, alarm, ring, askNotify, notify, speak, leave }
enum class Step { welcome, working, done, failed }

/** What the app says by itself, from the core. */
class Words(private val j: org.json.JSONObject) {
    val back: String = j.getString("back")
    val cancel: String = j.getString("cancel")
    val close: String = j.getString("close")
    val undo: String = j.getString("undo")
    val clear: String = j.getString("clear")
    val menu: String = j.getString("menu")
    val loading: String = j.getString("loading")
    fun less(of: String): String = j.getString("less").replace("{}", of)
    fun more(of: String): String = j.getString("more").replace("{}", of)
    val ticked: String = j.getString("ticked")
    val notTicked: String = j.getString("not_ticked")
    val chosen: String = j.getString("chosen")
    val on: String = j.getString("on")
    val off: String = j.getString("off")
    fun stepFinished(of: String): String = j.getString("step_finished").replace("{}", of)
    fun change(of: String): String = j.getString("change").replace("{}", of)
    fun upTo(of: String): String = j.getString("up_to").replace("{}", of)
    fun most(of: String): String = j.getString("most").replace("{}", of)
    val showMore: String = j.getString("show_more")
    val showLess: String = j.getString("show_less")
    val preview: String = j.getString("preview")
    val look: String = j.getString("look")
    val lookNote: String = j.getString("look_note")
    val colours: String = j.getString("colours")
    val coloursNote: String = j.getString("colours_note")
    val dark: String = j.getString("dark")
    val light: String = j.getString("light")
    val follow: String = j.getString("follow")
    val welcome: String = j.getString("welcome")
    val line: String = j.getString("line")
    val scan: String = j.getString("scan")
    val typeCode: String = j.getString("type_code")
    val findCode: String = j.getString("find_code")
    val code: String = j.getString("code")
    val useCode: String = j.getString("use_code")
    val other: String = j.getString("other")
    val looking: String = j.getString("looking")
    val connecting: String = j.getString("connecting")
    val found: String = j.getString("found")
    val done: String = j.getString("done")
    fun ready(of: String): String = j.getString("ready").replace("{}", of)
    val failed: String = j.getString("failed")
    val details: String = j.getString("details")
    val copy: String = j.getString("copy")
    val how: List<String> = j.getJSONArray("how").let { a -> List(a.length()) { a.getString(it) } }
}
