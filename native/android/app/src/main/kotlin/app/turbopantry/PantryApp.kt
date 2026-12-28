package app.turbopantry

import android.app.Application
import coil3.ImageLoader
import coil3.PlatformContext
import coil3.SingletonImageLoader
import coil3.network.okhttp.OkHttpNetworkFetcherFactory
import coil3.request.crossfade
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** Holds the one owner of the core, which outlives a screen: the voice service uses it without one. Pictures from the server may lie behind Cloudflare Access too: they carry the service token, and only to that server. */
class PantryApp : Application(), SingletonImageLoader.Factory {
    /** Made on the main thread, by whoever is first. */
    val model by lazy { Model(this) }
    suspend fun answer(command: String, captures: JSONObject): JSONObject = withContext(Dispatchers.Main) { model.voice(command, captures) }
    override fun newImageLoader(context: PlatformContext) = ImageLoader.Builder(context).components { add(OkHttpNetworkFetcherFactory(callFactory = { Wire.pictures })) }.crossfade(true).build()
}
