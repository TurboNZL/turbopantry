package app.turbopantry

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.lifecycle.lifecycleScope
import app.turbopantry.ui.App
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.ByteArrayOutputStream

class MainActivity : ComponentActivity() {
    private val model: Model by viewModels()
    private val scanner = registerForActivityResult(ScanContract()) { r -> r.contents?.let { model.ask("link", json("text" to it, "scanned" to true)) } }
    private val asker = registerForActivityResult(ActivityResultContracts.RequestPermission()) { } // without it the timers still ring in the app
    private val chooser = registerForActivityResult(ActivityResultContracts.PickVisualMedia()) { u -> lifecycleScope.launch { model.photo(u?.let { withContext(Dispatchers.IO) { small(it) } }) } }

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
    private fun follow(i: Intent) { if (i.action == Intent.ACTION_SEND) i.getStringExtra(Intent.EXTRA_TEXT)?.let { model.ask("link", json("text" to it)) } }
    override fun onStart() { super.onStart(); seen = true; model.shown(true) }
    override fun onStop() { seen = false; model.shown(false); super.onStop() }
    override fun onDestroy() { model.detach(this); super.onDestroy() }
    fun awake(on: Boolean) { if (on) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) }

    companion object { @Volatile var seen = false; private set }
}
