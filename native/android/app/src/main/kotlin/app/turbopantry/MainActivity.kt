package app.turbopantry

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.net.Uri
import androidx.core.content.IntentCompat
import android.os.Build
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.lifecycle.lifecycleScope
import app.turbopantry.ui.App
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.ByteArrayOutputStream

class MainActivity : ComponentActivity() {
    private val model by lazy { (application as PantryApp).model }
    private val scanner = registerForActivityResult(ScanContract()) { r -> r.contents?.let { model.ask("link", json("text" to it, "scanned" to true)) } }
    private val asker = registerForActivityResult(ActivityResultContracts.RequestPermission()) { } // without it the timers still ring in the app
    private val chooser = registerForActivityResult(ActivityResultContracts.PickVisualMedia()) { u -> lifecycleScope.launch { model.photo(u?.let { withContext(Dispatchers.IO) { small(it) } }) } }

    private val opener = registerForActivityResult(ActivityResultContracts.OpenDocument()) { u -> lifecycleScope.launch { model.pdf(u?.let { withContext(Dispatchers.IO) { bytes(it) } }) } }
    fun chooseFile() = opener.launch(arrayOf("application/pdf"))
    /** No more than the server takes, and one byte over so that it can say the file is too large. */
    private fun bytes(u: Uri): ByteArray? = try { contentResolver.openInputStream(u)?.use { it.readNBytes(5 * 1024 * 1024 + 1) } } catch (e: Exception) { null }

    fun scan() = scanner.launch(ScanOptions().setDesiredBarcodeFormats(ScanOptions.QR_CODE).setBeepEnabled(false).setOrientationLocked(false).setPrompt(""))
    fun choosePhoto() = chooser.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
    fun askNotify() { if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) asker.launch(Manifest.permission.POST_NOTIFICATIONS) }
    /** At most 1600 pixels: a phone's photo is several MB. */
    private fun small(u: Uri): ByteArray? = try {
        val b = ImageDecoder.decodeBitmap(ImageDecoder.createSource(contentResolver, u)) { d, info, _ -> d.allocator = ImageDecoder.ALLOCATOR_SOFTWARE; val most = maxOf(info.size.width, info.size.height); if (most > 1600) d.setTargetSize(maxOf(1, info.size.width * 1600 / most), maxOf(1, info.size.height * 1600 / most)) }
        ByteArrayOutputStream().also { b.compress(Bitmap.CompressFormat.JPEG, 85, it) }.toByteArray()
    } catch (e: java.io.IOException) { null }

    override fun onCreate(saved: Bundle?) {
        super.onCreate(saved); enableEdgeToEdge(); model.attach(this)
        if (saved == null) follow(intent)
        setContent { App(model) }
    }
    override fun onNewIntent(i: Intent) { super.onNewIntent(i); setIntent(i); follow(i) }
    private fun follow(i: Intent) {
        if (i.action != Intent.ACTION_SEND) return
        // only what another app hands over through Android itself: never a path into this app's own files
        val u = if (i.type == "application/pdf") IntentCompat.getParcelableExtra(i, Intent.EXTRA_STREAM, Uri::class.java)?.takeIf { it.scheme == "content" } else null
        // a file that cannot be read is still answered (empty), not dropped
        if (u != null) lifecycleScope.launch { withContext(Dispatchers.IO) { bytes(u) }.let { model.take(it ?: ByteArray(0)) } }
        else i.getStringExtra(Intent.EXTRA_TEXT)?.let { model.ask("link", json("text" to it)) }
    }
    override fun onStart() { super.onStart(); seen = true; model.shown(true) }
    override fun onStop() { seen = false; model.shown(false); super.onStop() }
    override fun onDestroy() { model.detach(this); super.onDestroy() }
    fun awake(on: Boolean) { if (on) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) }

    companion object { @Volatile var seen = false; private set }
}
