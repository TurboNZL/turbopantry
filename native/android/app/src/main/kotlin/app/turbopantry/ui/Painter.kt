@file:OptIn(ExperimentalLayoutApi::class, ExperimentalFoundationApi::class)

// Draws what the core describes (native/screens): each kind of part once, with the kit. Words, choices and rules are the core's. The `when`s over the names in
// Kinds.kt have no else on purpose: a part the core has and this cannot draw does not compile.
package app.turbopantry.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.*
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.grid.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.*
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.turbopantry.*
import app.turbopantry.R
import coil3.compose.AsyncImage
import kotlinx.coroutines.delay
import org.json.JSONArray
import org.json.JSONObject
import turbonzl.kit.*

/** What one page or sheet remembers while it shows: the text of its fields, and an action waiting for its yes. */
class Desk(private val send: (JSONObject, Any?, Map<String, String>) -> Unit) {
    val fields = mutableStateMapOf<String, String>()
    var waiting by mutableStateOf<Pair<JSONObject, Any?>?>(null)
    fun use(act: JSONObject, value: Any? = null) { if (act.has("ask")) waiting = act to value else send(act, value, fields.toMap()) }
    fun answer() { waiting?.let { (a, v) -> send(a, v, fields.toMap()) }; waiting = null }
}

/** Puts the keyboard away and lets go of a field. Clearing the focus would only give it to the first field on the page, the search box. */
val LocalRest = staticCompositionLocalOf<() -> Unit> { {} }

/** What to draw a row's corners like: the first and the last of a card are round. */
class Edge(val first: Boolean, val last: Boolean)

@Composable
fun Page(m: Model, s: JSONObject, desk: Desk, room: PaddingValues) {
    val state = rememberLazyGridState(); val gap = LocalLook.current.gap; val places = remember { HashMap<String, Int>() }; val look = s.text("look")
    LaunchedEffect(look) { places[look]?.let { state.animateScrollToItem(it, -240) } }
    val at = s.text("at"); val was = remember { arrayOf(at) }; LaunchedEffect(at) { if (was[0] != at) { was[0] = at; state.scrollToItem(0) } }
    BoxWithConstraints { val wide = maxWidth > 700.dp
        LazyVerticalGrid(GridCells.Fixed(if (wide) 4 else 2), Modifier.fillMaxSize().imePadding(), state, room, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            var n = 0; places.clear()
            fun whole(key: String, top: Dp, draw: @Composable LazyGridItemScope.() -> Unit) { n++; item(key, { GridItemSpan(maxLineSpan) }) { Box(Modifier.animateItem().padding(top = top)) { draw() } } }
            val pages = s.optJSONArray("parts_of").objects()
            if (s.act("back") == null && s.text("title").isNotEmpty()) whole("title", 0.dp) { Text(s.text("title"), Modifier.padding(start = 4.dp, bottom = 2.dp).semantics { heading() }, style = MaterialTheme.typography.headlineMedium) }
            if (pages.isNotEmpty()) whole("pages", 4.dp) { val along = rememberScrollState(); val nth = pages.indexOfFirst { it.text("id") == at }
                LaunchedEffect(nth, along.maxValue) { if (along.maxValue in 1..<Int.MAX_VALUE && pages.size > 1) along.animateScrollTo(along.maxValue * nth.coerceAtLeast(0) / (pages.size - 1)) } // the chosen one is in sight
                Row(Modifier.horizontalScroll(along), horizontalArrangement = Arrangement.spacedBy(6.dp)) { for (o in pages) Chip(o.text("label"), o.text("id") == at) { s.act("go")?.let { desk.use(it, o.text("id")) } } } }
            for ((i, x) in s.optJSONArray("sections").objects().withIndex()) {
                val id = "$at ${x.text("id").ifEmpty { "$i" }}"; val title = x.text("title"); val parts = x.optJSONArray("parts").objects(); places[x.text("id")] = n
                fun head() { if (title.isNotEmpty()) whole("$id title", 14.dp) { Text(title, Modifier.padding(start = 6.dp, bottom = 5.dp).semantics { heading() }, style = MaterialTheme.typography.titleSmall, color = LocalPalette.current.muted) } }
                when (SetKind.valueOf(x.text("set"))) {
                    SetKind.card -> whole(id, gap.coerceAtLeast(10.dp)) { if (title.isEmpty()) Column(Modifier.fillMaxWidth().card().padding(18.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) { Parts(m, parts, desk) } else Section(title) { Parts(m, parts, desk) } }
                    SetKind.bare -> { head(); whole(id, if (title.isEmpty()) 10.dp else 0.dp) { Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(10.dp)) { Parts(m, parts, desk) } } }
                    SetKind.lines -> { head(); parts.forEachIndexed { k, l -> n++; item("line ${l.text("id")}", { GridItemSpan(maxLineSpan) }) { Box(Modifier.animateItem().padding(top = if (k > 0) 2.dp else if (title.isEmpty()) 10.dp else 0.dp)) { LineRow(l, desk, Edge(k == 0, k == parts.lastIndex)) } } } }
                    SetKind.grid -> { head(); parts.forEach { t -> n++; item(t.text("id")) { Box(Modifier.animateItem().padding(top = 10.dp)) { TileOf(t, desk) } } } }
                }
            }
        }
    }
}

@Composable
fun SheetOf(m: Model, s: JSONObject, desk: Desk) {
    Sheet({ desk.use(s.getJSONObject("close")) }, s.text("title")) {
        Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(horizontal = 4.dp).padding(bottom = 12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) { Parts(m, s.optJSONArray("parts").objects(), desk) }
        val foot = s.optJSONArray("foot").objects(); if (foot.isNotEmpty()) Row(Modifier.fillMaxWidth().padding(bottom = 14.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) { for (b in foot) Press(b, desk, Modifier.weight(1f)) }
    }
    desk.waiting?.let { Question(it, desk) }
}

@Composable
fun Question(waiting: Pair<JSONObject, Any?>, desk: Desk) {
    val q = waiting.first.getJSONObject("ask"); val bad = q.optBoolean("bad")
    Ask({ desk.waiting = null }, q.text("title"), if (bad) R.drawable.ic_l_trash_2 else null, bad, confirm = { KButton(q.text("yes"), strong = !bad, bad = bad) { desk.answer() } }) { if (q.text("text").isNotEmpty()) Text(q.text("text"), style = MaterialTheme.typography.bodyLarge) }
}

fun icon(name: String): Int? = if (name.isEmpty()) null else when (IconName.valueOf(name)) {
    IconName.bookOpen -> R.drawable.ic_l_book_open
    IconName.`package` -> R.drawable.ic_l_package
    IconName.shoppingCart -> R.drawable.ic_l_shopping_cart
    IconName.settings -> R.drawable.ic_l_settings
    IconName.plus -> R.drawable.ic_l_plus
    IconName.trash2 -> R.drawable.ic_l_trash_2
    IconName.packageX -> R.drawable.ic_l_package_x
    IconName.undo2 -> R.drawable.ic_l_undo_2
    IconName.check -> R.drawable.ic_l_check
    IconName.pin -> R.drawable.ic_l_pin
    IconName.pencil -> R.drawable.ic_l_pencil
    IconName.slidersHorizontal -> R.drawable.ic_l_sliders_horizontal
    IconName.store -> R.drawable.ic_l_store
    IconName.listChecks -> R.drawable.ic_l_list_checks
    IconName.clock -> R.drawable.ic_l_clock
    IconName.users -> R.drawable.ic_l_users
    IconName.externalLink -> R.drawable.ic_l_external_link
    IconName.folderPlus -> R.drawable.ic_l_folder_plus
    IconName.link2 -> R.drawable.ic_l_link_2
    IconName.chefHat -> R.drawable.ic_l_chef_hat
    IconName.timer -> R.drawable.ic_l_timer
    IconName.pause -> R.drawable.ic_l_pause
    IconName.play -> R.drawable.ic_l_play
    IconName.x -> R.drawable.ic_l_x
    IconName.ellipsis -> R.drawable.ic_l_ellipsis
    IconName.packagePlus -> R.drawable.ic_l_package_plus
    IconName.packageMinus -> R.drawable.ic_l_package_minus
    IconName.equal -> R.drawable.ic_l_equal
    IconName.arrowUp -> R.drawable.ic_l_arrow_up
    IconName.arrowDown -> R.drawable.ic_l_arrow_down
    IconName.copy -> R.drawable.ic_l_copy
    IconName.scanLine -> R.drawable.ic_l_scan_line
    IconName.smartphone -> R.drawable.ic_l_smartphone
    IconName.merge -> R.drawable.ic_l_merge
    IconName.camera -> R.drawable.ic_l_camera
    IconName.bell -> R.drawable.ic_l_bell
}
@Composable
private fun colour(mark: String): Color? { val p = LocalPalette.current; return when (MarkKind.valueOf(mark)) { MarkKind.none -> null; MarkKind.good -> p.good; MarkKind.warn -> p.warn; MarkKind.bad -> p.bad; MarkKind.accent -> p.accent } }

// ---------- small things ----------
@Composable
fun Press(b: JSONObject, desk: Desk, modifier: Modifier = Modifier, before: () -> Unit = {}) {
    val tone = Tone.valueOf(b.text("tone")); val act = b.act()
    if (act == null) { Text(b.text("label"), modifier, textAlign = TextAlign.Center, style = MaterialTheme.typography.labelLarge, color = LocalPalette.current.muted); return }
    KButton(b.text("label"), modifier, strong = tone == Tone.strong, bad = tone == Tone.bad, enabled = b.optBoolean("enabled")) { before(); desk.use(act) }
}
private fun items(menu: JSONArray?, desk: Desk) = menu.objects().map { i -> MenuItem(i.text("label"), i.optBoolean("bad"), i.optBoolean("on"), i.optBoolean("group"), icon(i.text("icon"))) { desk.use(i.getJSONObject("act")) } }
@Composable
fun KeyOf(k: JSONObject, desk: Desk, size: Dp = 40.dp, bare: Boolean = false) {
    val menus = LocalMenus.current; val spot = remember { Spot() }; val on = k.optBoolean("enabled"); val name = k.text("label"); val draw = icon(k.text("icon")) ?: return; val id = "key:$name"
    val menu = k.optJSONArray("menu")
    IconKey(draw, name, Modifier.spot(spot).then(if (menu != null) Modifier.lent(id) else Modifier).graphicsLayer { alpha = if (on) 1f else 0.28f }.then(if (on) Modifier else Modifier.semantics { disabled() }), size, k.optBoolean("on"), bare) {
        if (!on) return@IconKey
        if (menu != null) menus.open = MenuSpec(spot.rect, items(menu, desk), key = id, glassy = !bare, face = { Glyph(draw, null, Modifier.size(size * 0.46f)) }) else k.act()?.let { desk.use(it) }
    }
}
@Composable
private fun Words(text: String, tone: Tone) { val p = LocalPalette.current; val t = MaterialTheme.typography; when (tone) {
    Tone.plain, Tone.strong -> Text(text, style = t.bodyLarge)
    Tone.quiet -> Text(text, style = t.bodyMedium, color = p.muted)
    Tone.title -> Text(text, Modifier.padding(top = 4.dp).semantics { heading() }, style = t.titleSmall)
    Tone.big -> Text(text, Modifier.semantics { heading() }, style = t.headlineMedium)
    Tone.warn -> Text(text, style = t.bodyMedium, color = p.warn)
    Tone.bad -> Text(text, style = t.bodyMedium, color = p.bad)
} }

/** Less, the number (which can be typed), more. All of it keeps its place whatever the number is. */
@Composable
private fun AmountOf(a: JSONObject, desk: Desk, size: Dp = 38.dp) {
    val p = LocalPalette.current; val of = a.text("of"); val set = a.act("set"); val less = a.act("less"); val more = a.act("more"); val rest = LocalRest.current
    Row(verticalAlignment = Alignment.CenterVertically) {
        Side(R.drawable.ic_l_minus, "Less: $of", less, desk, size)
        Column(Modifier.width(52.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            val now = a.text("text"); var typed by remember { mutableStateOf<TextFieldValue?>(null) }; var asked by remember { mutableStateOf(false) }
            // the whole number is chosen when it is touched, so that typing replaces it
            LaunchedEffect(asked) { if (asked) { delay(60); typed = typed?.let { it.copy(selection = TextRange(0, it.text.length)) } } }
            fun done() { val t = typed?.text?.trim(); typed = null; asked = false; if (t != null && t != now && t.isNotEmpty() && set != null) desk.use(set, t) }
            BasicTextField(typed ?: TextFieldValue(now), { if (typed != null) typed = it }, Modifier.fillMaxWidth().onFocusChanged { if (it.isFocused) { if (typed == null) { typed = TextFieldValue(now, TextRange(0, now.length)); asked = true } } else if (typed != null) done() }.semantics { contentDescription = "$of: $now ${a.text("unit")}" }, enabled = set != null, singleLine = true,
                textStyle = MaterialTheme.typography.titleSmall.copy(color = p.fg, textAlign = TextAlign.Center), cursorBrush = SolidColor(p.accent), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal, imeAction = ImeAction.Done), keyboardActions = KeyboardActions(onDone = { rest() }))
            if (a.text("unit").isNotEmpty()) Text(a.text("unit"), style = MaterialTheme.typography.labelSmall, color = p.muted, maxLines = 1, softWrap = false)
        }
        Side(R.drawable.ic_l_plus, "More: $of", more, desk, size)
    }
}
@Composable
private fun Side(icon: Int, name: String, act: JSONObject?, desk: Desk, size: Dp) = IconKey(icon, name, Modifier.graphicsLayer { alpha = if (act != null) 1f else 0.28f }.then(if (act != null) Modifier else Modifier.semantics { disabled() }), size, bare = true, ink = LocalPalette.current.fg) { act?.let { desk.use(it) } }

// ---------- the one row ----------
@Composable
fun LineRow(l: JSONObject, desk: Desk, edge: Edge?) {
    val p = LocalPalette.current; val look = LocalLook.current; val t = MaterialTheme.typography; val menus = LocalMenus.current; val haptic = LocalHapticFeedback.current; val source = remember { MutableInteractionSource() }
    val act = l.act(); val menu = l.optJSONArray("menu"); val mark = colour(l.text("mark")); val ticked = if (l.has("ticked")) l.optBoolean("ticked") else null; val long = l.optBoolean("long")
    // ticked first, and then it goes: the tap is answered at once, and the line leaves after it has been seen
    var leaving by remember { mutableStateOf(false) }
    LaunchedEffect(leaving) { if (leaving && act != null) { delay(320); desk.use(act); delay(900); leaving = false } }
    val finger = remember { Finger() }; var corner by remember { mutableStateOf(Offset.Zero) }; val drop = with(LocalDensity.current) { 21.dp.toPx() }
    val inner = if (look.grouped) 6.dp else minOf(look.card, 5.dp); val shape = if (edge == null) RoundedCornerShape(minOf(look.card, 12.dp)) else { val a = if (edge.first) look.card else inner; val b = if (edge.last) look.card else inner; RoundedCornerShape(a, a, b, b) }
    val faded by animateFloatAsState(if (l.optBoolean("dim") || leaving) 0.5f else 1f, label = "dim"); val good by animateColorAsState(if (leaving) p.good.copy(alpha = 0.16f) else Color.Transparent, label = "good")
    val struck = if (leaving || ticked == true) TextDecoration.LineThrough else null
    val hold: (() -> Unit)? = if (menu == null) null else ({ haptic.performHapticFeedback(HapticFeedbackType.LongPress); menus.open = MenuSpec(Rect(corner + finger.at, drop), items(menu, desk), l.text("title")) })
    Row(Modifier.fillMaxWidth().onGloballyPositioned { corner = it.positionInRoot() }.follow(finger).then(if (edge != null) Modifier.squeeze(source, 0.985f).card(shape) else Modifier).clip(shape).background(good)
        .then(if (act != null || hold != null) Modifier.combinedClickable(source, LocalIndication.current, enabled = !leaving, onLongClick = hold, onClick = { if (act != null) { if (l.optBoolean("leaves")) { haptic.performHapticFeedback(HapticFeedbackType.Confirm); leaving = true } else desk.use(act) } }) else Modifier)
        .heightIn(min = if (edge != null) 52.dp else 46.dp).padding(start = if (edge != null) 14.dp else 2.dp, end = 4.dp, top = 3.dp, bottom = 3.dp), verticalAlignment = Alignment.CenterVertically) {
        if (ticked != null) { Box(Modifier.semantics { stateDescription = if (ticked) "ticked" else "not ticked" }) { Mark(ticked) }; Spacer(Modifier.width(12.dp)) }
        else if (leaving) { Glyph(R.drawable.ic_l_check, null, Modifier.size(20.dp), p.good); Spacer(Modifier.width(10.dp)) }
        val value = l.text("value"); val note = l.text("note")
        if (mark != null && ticked == null && note.isNotEmpty()) { Box(Modifier.size(9.dp).clip(CircleShape).background(mark)); Spacer(Modifier.width(11.dp)) }
        icon(l.text("icon"))?.let { Glyph(it, null, Modifier.size(18.dp), if (note.isEmpty() && mark != null) mark else p.accent); Spacer(Modifier.width(10.dp)) }
        val lead = l.text("lead")
        Column(Modifier.weight(1f).graphicsLayer { alpha = faded }.padding(vertical = if (long) 8.dp else 2.dp)) {
            Text(buildAnnotatedString { if (lead.isNotEmpty()) { withStyle(SpanStyle(fontWeight = FontWeight.Bold)) { append(lead) }; append(" ") }; append(l.text("title")); if (long && note.isNotEmpty() && ticked != null) withStyle(SpanStyle(color = p.muted)) { append(", $note") } }, style = t.bodyLarge, fontWeight = if (long) null else FontWeight.Medium, textDecoration = struck, maxLines = if (long) 6 else if (l.has("amount")) 2 else 1, overflow = TextOverflow.Ellipsis)
            if (note.isNotEmpty() && !(long && ticked != null)) Text(note, style = t.bodySmall, color = p.muted, maxLines = if (long) 3 else 1, overflow = TextOverflow.Ellipsis)
        }
        if (value.isNotEmpty()) Text(value, Modifier.padding(horizontal = 10.dp), style = t.labelLarge, color = if (note.isEmpty()) mark ?: p.muted else p.muted, maxLines = 1)
        if (!leaving) { l.optJSONObject("amount")?.let { AmountOf(it, desk) }; for (k in l.optJSONArray("keys").objects()) KeyOf(k, desk, bare = true) }
    }
}

@Composable
private fun TileOf(t: JSONObject, desk: Desk) {
    val menus = LocalMenus.current; val haptic = LocalHapticFeedback.current; val shape = RoundedCornerShape(LocalLook.current.card); val source = remember { MutableInteractionSource() }; val finger = remember { Finger() }; var corner by remember { mutableStateOf(Offset.Zero) }; val drop = with(LocalDensity.current) { 21.dp.toPx() }
    Column(Modifier.fillMaxWidth().onGloballyPositioned { corner = it.positionInRoot() }.follow(finger).squeeze(source, 0.97f).card(shape).clip(shape).combinedClickable(source, LocalIndication.current, onLongClick = { haptic.performHapticFeedback(HapticFeedbackType.LongPress); menus.open = MenuSpec(Rect(corner + finger.at, drop), items(t.optJSONArray("menu"), desk), t.text("title")) }) { desk.use(t.getJSONObject("act")) }) {
        Photo(t.text("picture"), Modifier.fillMaxWidth().aspectRatio(4 / 3f))
        Column(Modifier.padding(horizontal = 12.dp, vertical = 10.dp)) { Text(t.text("title"), style = MaterialTheme.typography.titleSmall, maxLines = 2, minLines = 2, overflow = TextOverflow.Ellipsis); Text(t.text("note"), style = MaterialTheme.typography.bodySmall, color = LocalPalette.current.muted, maxLines = 1) }
    }
}
@Composable
private fun Photo(url: String, modifier: Modifier) { val p = LocalPalette.current
    Box(modifier.background(p.fg.copy(alpha = 0.05f)), contentAlignment = Alignment.Center) { Glyph(R.drawable.ic_l_book_open, null, Modifier.size(30.dp), p.muted.copy(alpha = 0.6f)); if (url.isNotEmpty()) AsyncImage(url, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop) }
}

// ---------- the parts ----------
@Composable
fun ColumnScope.Parts(m: Model, all: List<JSONObject>, desk: Desk) {
    // rows that follow each other stand together, without the room between other parts
    var i = 0
    while (i < all.size) { val from = i; if (all[i].text("part") != PartKind.line.name) { One(m, all, i, desk); i++; continue }; while (i < all.size && all[i].text("part") == PartKind.line.name) i++; key("rows $from") { Column { for (k in from until i) One(m, all, k, desk) } } }
}
@Composable
private fun ColumnScope.One(m: Model, all: List<JSONObject>, i: Int, desk: Desk) = all[i].let { p -> key(p.text("id").ifEmpty { p.optJSONObject("field")?.text("id") ?: p.text("label") }.ifEmpty { "$i" }, p.text("part")) { PartOf(m, p, desk) } }

@Composable
private fun ColumnScope.PartOf(m: Model, p: JSONObject, desk: Desk) {
    val act = p.act(); fun use(v: Any?) { if (act != null) desk.use(act, v) }
    when (PartKind.valueOf(p.text("part"))) {
        PartKind.text -> Words(p.text("text"), Tone.valueOf(p.text("tone")))
        PartKind.switch -> Column { var on by remember(p.toString()) { mutableStateOf(p.optBoolean("on")) }; Toggle(p.text("label"), on) { on = it; use(it) }; if (p.text("note").isNotEmpty()) Small(p.text("note")) }
        PartKind.choices -> {
            val on = p.optJSONArray("on").words(); val all = p.optJSONArray("options").objects()
            when (Spread.valueOf(p.text("set"))) {
                Spread.pill -> Segments(all.map { o -> Seg(o.text("label"), o.text("id") in on, if (o.text("label").length > 10) 1.7f else 1f) { use(o.text("id")) } })
                Spread.chips -> FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) { for (o in all) Chip(o.text("label"), o.text("id") in on) { use(o.text("id")) } }
            }
        }
        PartKind.pick -> Picker(p) { use(it) }
        PartKind.number -> Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) { Column(Modifier.weight(1f)) { Text(p.text("label"), style = MaterialTheme.typography.bodyLarge); if (p.text("note").isNotEmpty()) Small(p.text("note")) }; AmountOf(p.getJSONObject("amount"), desk, 42.dp) }
        PartKind.buttons -> FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) { for (b in p.optJSONArray("buttons").objects()) { val i = icon(b.text("icon")); if (i != null && b.text("tone") == Tone.plain.name && b.optBoolean("enabled")) Chip(b.text("label"), false, leading = { Glyph(i, null, Modifier.size(16.dp)) }) { b.act()?.let { desk.use(it) } } else Press(b, desk) } }
        PartKind.field -> Typed(p.getJSONObject("field"), desk)
        PartKind.line -> LineRow(p, desk, null)
        PartKind.link -> Row(Modifier.fillMaxWidth().card().clip(RoundedCornerShape(LocalLook.current.card)).clickable { use(null) }.padding(16.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) { icon(p.text("icon"))?.let { Glyph(it, null, Modifier.size(24.dp), LocalPalette.current.accent) }; Column { Text(p.text("title"), style = MaterialTheme.typography.titleSmall); Small(p.text("note")) } }
        PartKind.tile -> TileOf(p, desk)
        PartKind.picture -> Photo(p.text("url"), Modifier.fillMaxWidth().aspectRatio(16 / 10f).clip(RoundedCornerShape(LocalLook.current.card)))
        PartKind.step -> StepOf(p, desk)
        PartKind.code -> { val text = p.text("text"); val b = remember(text) { com.journeyapps.barcodescanner.BarcodeEncoder().encodeBitmap(text, com.google.zxing.BarcodeFormat.QR_CODE, 640, 640).asImageBitmap() }; Image(b, p.text("label"), Modifier.align(Alignment.CenterHorizontally).size(260.dp).clip(RoundedCornerShape(12.dp)), filterQuality = FilterQuality.None) }
        PartKind.busy -> Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) { Loading(Modifier.size(28.dp)); Words(p.text("text"), Tone.quiet) }
        PartKind.blank -> icon(p.text("icon"))?.let { Blank(it, p.text("text")) }
        PartKind.appearance -> {
            val name = p.text("act"); fun set(what: String, v: Any) = desk.use(json("act" to name, "of" to what), v)
            val words = PreviewWords(p.text("search"), p.text("add"), p.text("title"), p.optJSONArray("lines").let { a -> List(a!!.length()) { a.getJSONArray(it).let { l -> l.getString(0) to l.getString(1) } } }, p.optJSONArray("menu").words())
            AppearancePanel(m.look.text("style").ifEmpty { "liquid" }, m.look.text("palette").ifEmpty { "purple" }, m.look.optBoolean("follow", true), m.palettes, words, { set("style", it) }, { set("palette", it) }, { set("follow", it) })
        }
    }
}

/** Few choices open a menu; many open a sheet with their headings, because a menu of fifty is no menu. */
@Composable
private fun Picker(p: JSONObject, choose: (String) -> Unit) {
    val all = p.optJSONArray("options").objects(); val on = p.text("on"); if (all.none { it.has("group") }) { Pick(p.text("label"), all.map { it.text("id") }, on, { id -> all.firstOrNull { it.text("id") == id }?.text("label").orEmpty() }, { null }) { choose(it) }; return }
    var open by remember { mutableStateOf(false) }
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) { Text(p.text("label"), Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium); KButton(all.firstOrNull { it.text("id") == on }?.text("label") ?: on) { open = true } }
    if (open) Sheet({ open = false }, p.text("label")) { Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(bottom = 16.dp)) {
        var group = ""; for (o in all) { val g = o.text("group"); if (g != group) { group = g; Text(g, Modifier.padding(start = 6.dp, top = 14.dp, bottom = 4.dp), style = MaterialTheme.typography.titleSmall, color = LocalPalette.current.muted) }
            Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(minOf(LocalLook.current.card, 12.dp))).clickable { open = false; choose(o.text("id")) }.padding(horizontal = 8.dp, vertical = 9.dp), verticalAlignment = Alignment.CenterVertically) { Text(o.text("label"), Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge); if (o.text("id") == on) Glyph(R.drawable.ic_l_check, "Chosen", Modifier.size(18.dp), LocalPalette.current.accent) } }
    } }
}

@Composable
private fun Typed(f: JSONObject, desk: Desk) {
    val id = f.text("id"); val lines = f.optInt("lines", 1); val kind = Typing.valueOf(f.text("kind")); val single = lines == 1
    val plain = LocalTextStyle.current
    KField(desk.fields[id] ?: f.text("text"), { desk.fields[id] = it }, f.text("label"), Modifier.fillMaxWidth().then(if (single) Modifier else Modifier.heightIn(min = (30 + lines * 24).dp)), single, if (kind == Typing.secret) PasswordVisualTransformation() else VisualTransformation.None,
        when (kind) {
            Typing.words -> KeyboardOptions(capitalization = KeyboardCapitalization.Sentences); Typing.title -> KeyboardOptions(capitalization = KeyboardCapitalization.Sentences)
            Typing.number -> KeyboardOptions(keyboardType = KeyboardType.Decimal); Typing.address -> KeyboardOptions(keyboardType = KeyboardType.Uri, autoCorrectEnabled = false)
            Typing.secret -> KeyboardOptions(keyboardType = KeyboardType.Password, autoCorrectEnabled = false); Typing.code -> KeyboardOptions(autoCorrectEnabled = false)
        }, style = plain)
}

/** A step of the method. `act`: somebody is cooking by it, so it is large and can be ticked. */
@Composable
private fun StepOf(s: JSONObject, desk: Desk) {
    val p = LocalPalette.current; val act = s.act(); val done = s.optBoolean("done"); val now = s.optBoolean("now"); val shape = RoundedCornerShape(LocalLook.current.card)
    val style = if (act != null) MaterialTheme.typography.headlineSmall.copy(fontWeight = FontWeight.Normal) else MaterialTheme.typography.bodyLarge
    val body = buildAnnotatedString { for (x in s.optJSONArray("spans").objects()) { val go = x.act()
        if (go != null) withLink(LinkAnnotation.Clickable(go.optJSONObject("of")?.text("says") ?: x.text("text"), TextLinkStyles(SpanStyle(color = p.accent, fontWeight = FontWeight.SemiBold, textDecoration = TextDecoration.Underline))) { desk.use(go) }) { append(x.text("text")) }
        else if (x.optBoolean("bold")) withStyle(SpanStyle(fontWeight = FontWeight.Bold)) { append(x.text("text")) } else append(x.text("text")) } }
    val box = if (act == null) Modifier else Modifier.card(shape).clip(shape).then(if (now) Modifier.border(2.dp, p.accent, shape) else Modifier).clickable { desk.use(act) }.padding(16.dp)
    Row(Modifier.fillMaxWidth().then(box), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Box(Modifier.padding(top = 1.dp).size(if (act != null) 34.dp else 26.dp).clip(CircleShape).background(if (done) p.good else p.accent), contentAlignment = Alignment.Center) { if (done) Glyph(R.drawable.ic_l_check, "Done", Modifier.size(18.dp), p.bg) else Text("${s.optInt("number")}", color = p.accentInk, style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.Bold) }
        Text(body, Modifier.weight(1f).graphicsLayer { alpha = if (done) 0.5f else 1f }, style = style)
    }
}
