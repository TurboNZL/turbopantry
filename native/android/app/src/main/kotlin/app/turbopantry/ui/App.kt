@file:OptIn(ExperimentalLayoutApi::class)

// The window: the page, the bar above it, the page's own buttons and the dock below it. What is in them comes from the core.
package app.turbopantry.ui

import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.compose.animation.*
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.ui.input.pointer.pointerInput
import kotlin.math.abs
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.turbopantry.*
import app.turbopantry.R
import com.kyant.backdrop.backdrops.LayerBackdrop
import com.kyant.backdrop.backdrops.layerBackdrop
import com.kyant.backdrop.backdrops.rememberLayerBackdrop
import org.json.JSONObject
import turbonzl.kit.underClock
import turbonzl.kit.*
import turbonzl.kit.Words as KitWords

@Composable
fun App(m: Model) {
    val join = m.window?.getJSONObject("screen")?.optJSONObject("join"); val chosen = m.look.text("style").ifEmpty { null }; val tour = rememberTour(chosen, m.plain.text("style")) // until somebody has chosen, the first screen shows what there is
    KitTheme(if (join != null) tour.style else m.style, m.palette, m.follow, m.palettes) {
        val menus = remember { Menus() }; val layers = remember { Layers() }
        if (LocalLook.current.glass) LaunchedEffect(Unit) { GlassStage.open() }
        CompositionLocalProvider(LocalMenus provides menus, LocalLayers provides layers, LocalSaid provides m.words, LocalWords provides KitWords(m.words.back, m.words.cancel)) { Box(Modifier.fillMaxSize().background(LocalPalette.current.bg)) { m.window?.let { if (join != null) First(m, it.getJSONObject("screen"), join, tour, layers) else Shell(m, it, menus, layers) } } }
    }
}

/** The first screen. The kit draws it; how far it is, and every sentence about this app, comes from the core. */
@Composable
private fun First(m: Model, s: JSONObject, j: JSONObject, tour: Tour, layers: Layers) {
    val behind = rememberLayerBackdrop(); val desk = remember { Desk { a, v, f -> m.use(a, v, f) } }; fun use(what: String, v: Any? = null) = j.act(what)?.let { m.use(it, v, desk.fields.toMap()) }
    val how = j.optJSONArray("how").words(); val round = j.optJSONArray("icons").words(); val things = remember(round) { round.mapNotNull { icon(it) }.map { Thing(it) } }
    val words = remember(how) { val w = m.words; ConnectWords(j.text("app"), w.welcome, j.text("line"), w.scan, w.typeCode, w.findCode, how.zip(HowPicture.entries) { t, p -> How(p, t) }, w.code, w.useCode, w.other, w.looking, w.connecting, w.found, w.done, { w.ready(it) }, w.failed, w.details, w.copy) }
    val state = when (Step.valueOf(j.text("step"))) { Step.welcome -> Joining.Welcome; Step.working -> Joining.Working(j.text("found").ifEmpty { null }); Step.done -> Joining.Done(j.text("found")); Step.failed -> Joining.Failed(j.text("why"), j.text("fix"), j.text("detail")) { use("help") } }
    BackHandler { m.ask("back") }
    Box(Modifier.fillMaxSize()) {
        Box(Modifier.fillMaxSize().then(if (layers.all.any { !it.leaving }) Modifier.clearAndSetSemantics { } else Modifier).layerBackdrop(behind)) {
            ConnectPage(words, state, things, scan = { use("scan") }, code = { t -> m.wrong(t).also { if (it == null) j.act("code")?.let { a -> m.use(a, null, mapOf("code" to t)) } } }, copy = { use("copy", it) }, back = { use("back") }, opened = { use("opened", tour.style) }, tour = tour, other = { Parts(m, j.optJSONArray("other").objects(), desk) }) { size ->
                // the emblem fills only the middle of its drawing
                Box(Modifier.size(size), contentAlignment = Alignment.Center) { Image(painterResource(R.drawable.ic_launcher_foreground), j.text("app"), Modifier.requiredSize(size * (108f / 55f))) }
            }
        }
        Box(Modifier.align(Alignment.BottomCenter).navigationBarsPadding().padding(12.dp)) { Notice(m.said?.text, behind, m.words.undo, null) { m.hush() } }
        s.optJSONObject("sheet")?.let { x -> key(x.text("key")) { val own = remember { Desk { a, v, f -> m.use(a, v, f) } }; SheetOf(m, x, own) } }
        LayerHost(layers, behind)
    }
}

@Composable
private fun Shell(m: Model, w: JSONObject, menus: Menus, layers: Layers) {
    val behind = rememberLayerBackdrop(); val look = LocalLook.current; val density = LocalDensity.current; val keyboard = LocalSoftwareKeyboardController.current; val nowhere = remember { FocusRequester() }
    val key = w.text("key"); val s = w.getJSONObject("screen"); val tabs = w.optJSONArray("tabs").objects(); val at = tabs.indexOfFirst { it.text("id") == w.text("tab") }; val full = s.optBoolean("full"); val place = Place(key, w.optInt("depth"), at)
    val pages = rememberSaveableStateHolder(); val typing = WindowInsets.isImeVisible; val attached = !look.glass && !look.grouped
    var top by remember { mutableIntStateOf(0) }; var bottom by remember { mutableIntStateOf(0) }
    val desk = remember(key) { Desk { a, v, f -> m.use(a, v, f) } }
    fun rest() { keyboard?.hide(); nowhere.requestFocus() }
    val activity = LocalActivity.current as? MainActivity; DisposableEffect(full) { activity?.awake(full); onDispose { activity?.awake(false) } }
    BackHandler { m.ask("back") }
    Box(Modifier.fillMaxSize()) {
        // clearing the focus would only give it to the first field on the screen: it goes here instead
        Box(Modifier.size(0.dp).focusRequester(nowhere).focusable())
        val under = if (layers.all.any { !it.leaving }) Modifier.clearAndSetSemantics { } else Modifier // under a sheet the page cannot be reached, by a screen reader either
        val turns = if (full) s.optJSONArray("foot").objects().flatMap { it.optJSONArray("buttons").objects() }.filter { it.optBoolean("enabled") && it.optJSONObject("act")?.text("act") == "turn" }.map { it.getJSONObject("act") } else emptyList()
        val swiped by rememberUpdatedState(turns); val far = with(density) { 70.dp.toPx() }
        Box(Modifier.fillMaxSize().then(under).then(if (full) Modifier.pointerInput(desk) { var by = 0f; detectHorizontalDragGestures(onDragStart = { by = 0f }, onDragEnd = { if (abs(by) > far) swiped.firstOrNull { (it.optInt("of") > 0) == (by < 0) }?.let { desk.use(it) } }) { _, d -> by += d } } else Modifier).layerBackdrop(behind).wash()) {
            val room = with(density) { PaddingValues(start = 12.dp, end = 12.dp, top = top.toDp() + 6.dp, bottom = bottom.toDp() + 14.dp) }
            AnimatedContent(place, Modifier.underClock(), label = "page", contentKey = { it.key }, transitionSpec = {
                val right = if (targetState.depth != initialState.depth) targetState.depth > initialState.depth else targetState.tab >= initialState.tab
                (slideInHorizontally(spring(dampingRatio = 0.9f, stiffness = 500f)) { if (right) it / 5 else -it / 5 } + fadeIn()) togetherWith fadeOut(spring(stiffness = 1500f))
            }) { p -> m.drawn[p.key]?.let { x -> pages.SaveableStateProvider(p.key) { Page(m, x, if (p.key == key) desk else remember { Desk { _, _, _ -> } }, room) } } }
        }
        if (look.grouped) { val bg = LocalPalette.current.bg; Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(with(density) { bottom.toDp() } + 18.dp).background(Brush.verticalGradient(0f to bg.copy(alpha = 0f), 0.22f to bg, 1f to bg))) }
        Column(Modifier.align(Alignment.TopCenter).then(under).onSizeChanged { top = it.height }.statusBarsPadding().padding(horizontal = 10.dp, vertical = 6.dp)) { key(key) { TopBar(s, desk, behind, ::rest) } }
        val sides = if (attached) 0.dp else if (look.grouped) 8.dp else 12.dp
        Column(Modifier.align(Alignment.BottomCenter).then(under).imePadding(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            // a message does not push the page about: only what stays counts as room taken
            Box(Modifier.padding(horizontal = sides.coerceAtLeast(8.dp))) { val n = m.said; Notice(n?.text, behind, m.words.undo, n?.undo?.let { u -> { m.hush(); m.use(u, null, emptyMap()) } }) { m.hush() } }
            Column(Modifier.onSizeChanged { bottom = it.height }.then(if (attached && !full && tabs.isNotEmpty()) Modifier else Modifier.navigationBarsPadding()).then(if (typing || !attached) Modifier.padding(bottom = 8.dp) else Modifier), verticalArrangement = Arrangement.spacedBy(if (look.grouped) 2.dp else 8.dp)) {
                val inset = Modifier.padding(horizontal = sides.coerceAtLeast(8.dp))
                w.optJSONArray("running").objects().let { all -> if (all.isNotEmpty() && !typing) Column(inset.fillMaxWidth().bar(behind, RoundedCornerShape(minOf(look.card, 26.dp)), pane = 2).padding(horizontal = 4.dp)) { for (l in all) key(l.text("id")) { LineRow(l, desk, null) } } }
                val foot = s.optJSONArray("foot").objects()
                if (foot.isNotEmpty() && !typing) Row(inset.fillMaxWidth().bar(behind, RoundedCornerShape(if (look.glass) 32.dp else minOf(look.card, 26.dp)), pane = 2).padding(8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) { FootOf(foot, desk) { rest() } }
                key(key) { Aside(s, desk, inset.bar(behind, RoundedCornerShape(if (look.glass) 28.dp else minOf(look.card, 26.dp)), pane = 2)); Box(inset) { Column { FindBar(s, desk, behind, ::rest) } } }
                // with the keyboard up, what is being typed gets the room
                if (tabs.isNotEmpty() && !typing && !full) Box(Modifier.padding(horizontal = sides)) { Dock(tabs.map { DockItem(icon(it.text("icon")) ?: R.drawable.ic_l_check, it.text("label"), it.text("count").toIntOrNull() ?: 0) }, at.coerceAtLeast(0), behind) { i -> m.use(json("act" to "tab"), tabs[i].text("id"), emptyMap()) } }
            }
        }
        s.optJSONObject("sheet")?.let { x -> key(x.text("key")) { val own = remember { Desk { a, v, f -> m.use(a, v, f) } }; SheetOf(m, x, own) } }
        desk.waiting?.let { Question(it, desk) }
        LayerHost(layers, behind); MenuHost(menus, behind) // over everything else
    }
}
private data class Place(val key: String, val depth: Int, val tab: Int)

@Composable
private fun TopBar(s: JSONObject, desk: Desk, behind: LayerBackdrop, rest: () -> Unit) {
    val p = LocalPalette.current; val l = LocalLook.current; val apart = l.glass || l.expressive; val back = s.act("back"); val tools = if (s.optJSONObject("find") == null) s.optJSONArray("tools").objects() else emptyList(); val high = if (apart) 50.dp else 44.dp
    val keys = @Composable { for (k in tools) KeyOf(k, desk, high) }
    if (back != null) Row(Modifier.fillMaxWidth().then(if (apart) Modifier.padding(vertical = 3.dp) else Modifier.bar(behind).padding(6.dp)), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        IconKey(R.drawable.ic_l_arrow_left, LocalWords.current.back, size = high) { rest(); desk.use(back) }
        val box = when { l.glass -> Modifier.height(high).glass(behind, 100.dp); l.expressive -> Modifier.height(high).clip(RoundedCornerShape(100.dp)).background(p.ex.s2); else -> Modifier.height(high) }
        if (s.text("title").isEmpty()) Spacer(Modifier.weight(1f)) else Row(Modifier.weight(1f).then(box).padding(horizontal = 18.dp), verticalAlignment = Alignment.CenterVertically) { Text(s.text("title"), style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis) }
        keys()
    }
}

/** The box to type in, under the thumb. The page's own keys ride with it. */
@Composable
private fun FindBar(s: JSONObject, desk: Desk, behind: LayerBackdrop, rest: () -> Unit) {
    val find = s.optJSONObject("find") ?: return; val l = LocalLook.current; val tools = s.optJSONArray("tools").objects(); val high = if (l.glass || l.expressive) 50.dp else 44.dp
    val keys = @Composable { for (k in tools) KeyOf(k, desk, high) }
        val turn = find.optInt("turn"); var text by remember(turn) { val t = find.text("text"); mutableStateOf(TextFieldValue(t, TextRange(t.length))) }; val live = find.getJSONObject("live")
        // the emblem fills only the middle of its drawing
        SearchBar(text, { val was = text.text; text = it; if (it.text != was) desk.use(live, it.text) }, find.text("hint"), find.text("clear"), behind, onFocus = {}, onSearch = { rest(); desk.use(find.getJSONObject("enter")) }, onClear = {}, emblem = { Image(painterResource(R.drawable.ic_launcher_foreground), null, Modifier.requiredSize(64.dp)) }) { Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) { keys() } }
}
/** What the layout puts to the side: on a phone, one line of small buttons above the box. */
@Composable
private fun Aside(s: JSONObject, desk: Desk, ground: Modifier) {
    val buttons = s.optJSONArray("sections").objects().filter { it.text("area") == "side" }.flatMap { it.optJSONArray("parts").objects() }.flatMap { it.optJSONArray("buttons").objects() }
    if (buttons.isNotEmpty()) Row(ground.fillMaxWidth().padding(horizontal = 8.dp, vertical = 6.dp).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) { for (b in buttons) Chip(b.text("label"), false, leading = { Glyph(R.drawable.ic_l_plus, null, Modifier.size(16.dp)) }) { b.act()?.let { desk.use(it) } } }
}
