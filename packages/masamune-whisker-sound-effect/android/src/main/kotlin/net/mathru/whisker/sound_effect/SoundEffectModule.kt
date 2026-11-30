// Short sound effects with SoundPool.
//
// Sounds use AudioAttributes.USAGE_ASSISTANCE_SONIFICATION, so silent / vibrate mode silences
// them. `play` is synchronous and returns as soon as playback starts; playing a sound again
// stops its previous stream and starts it over.

package net.mathru.whisker.sound_effect

import android.content.Context
import android.media.AudioAttributes
import android.media.SoundPool
import org.json.JSONArray
import rs.whisker.runtime.Module
import rs.whisker.runtime.ModuleDefinition
import rs.whisker.runtime.WhiskerApplication
import rs.whisker.runtime.WhiskerModule
import rs.whisker.runtime.WhiskerPromise
import java.io.File
import java.io.FileNotFoundException

@WhiskerModule
class SoundEffectModule : Module() {
    override fun definition() = ModuleDefinition {
        Name("SoundEffect")

        // preload({ sounds: [{ id, path }] }) -> null once every sound is decoded
        AsyncFunction("preload") { args, promise ->
            val sounds = Bridge.args(args).optJSONArray("sounds") ?: JSONArray()
            // SoundPool reports load completion on the Looper it was created on.
            Bridge.onMain {
                try {
                    SoundEffects.preload(sounds, promise)
                } catch (error: Throwable) {
                    Bridge.reject(promise, error)
                }
            }
        }

        // play({ id }) -> null; restarts the sound when it is already playing
        Function("play") { args ->
            val id = Bridge.args(args).optString("id")
            if (SoundEffects.play(id)) Bridge.ok(null) else Bridge.err(IllegalStateException("sound is not preloaded: $id"))
        }
    }
}

internal object SoundEffects {
    private const val ASSET_PREFIX = "file:///android_asset/"
    private const val MAX_STREAMS = 4

    private var pool: SoundPool? = null
    /** Sound id -> SoundPool sample id (only samples that finished loading). */
    private val samples = HashMap<String, Int>()
    /** Sound id -> the stream it last played on. */
    private val streams = HashMap<String, Int>()
    /** Sample id -> the preload call waiting for it. */
    private val pending = HashMap<Int, Batch>()

    private class Batch(val promise: WhiskerPromise, var remaining: Int) {
        val loaded = HashMap<String, Int>()
        var failure: String? = null
    }

    private fun pool(): SoundPool = pool ?: SoundPool.Builder()
        .setMaxStreams(MAX_STREAMS)
        .setAudioAttributes(
            AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
                .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                .build(),
        )
        .build()
        .also { created ->
            created.setOnLoadCompleteListener { _, sampleId, status -> onLoaded(sampleId, status) }
            pool = created
        }

    /** Must run on the main thread. */
    @Synchronized
    fun preload(sounds: JSONArray, promise: WhiskerPromise) {
        if (sounds.length() == 0) {
            Bridge.resolve(promise, null)
            return
        }
        val context = WhiskerApplication.appContext
            ?: throw IllegalStateException("WhiskerApplication.appContext is not initialized")
        val pool = pool()
        val batch = Batch(promise, sounds.length())
        val started = mutableListOf<Pair<String, Int>>()
        for (i in 0 until sounds.length()) {
            val sound = sounds.getJSONObject(i)
            val id = sound.getString("id")
            val sampleId = load(context, pool, sound.getString("path"))
            if (sampleId == 0) throw IllegalStateException("failed to load sound: $id")
            started.add(id to sampleId)
        }
        for ((id, sampleId) in started) {
            batch.loaded[id] = sampleId
            pending[sampleId] = batch
        }
    }

    @Synchronized
    private fun onLoaded(sampleId: Int, status: Int) {
        val batch = pending.remove(sampleId) ?: return
        if (status != 0) {
            val id = batch.loaded.entries.firstOrNull { it.value == sampleId }?.key
            batch.failure = "failed to decode sound: $id (status $status)"
        }
        batch.remaining -= 1
        if (batch.remaining > 0) return
        val failure = batch.failure
        if (failure != null) {
            Bridge.reject(batch.promise, failure)
            return
        }
        for ((id, sample) in batch.loaded) {
            samples.put(id, sample)?.takeIf { it != sample }?.let { old -> pool?.unload(old) }
        }
        Bridge.resolve(batch.promise, null)
    }

    @Synchronized
    fun play(id: String): Boolean {
        val pool = pool ?: return false
        val sample = samples[id] ?: return false
        streams.remove(id)?.let { pool.stop(it) }
        val stream = pool.play(sample, 1f, 1f, 1, 0, 1f)
        if (stream == 0) return false
        streams[id] = stream
        return true
    }

    /** Loads a whisker-asset URI (`file:///android_asset/…`), a `file://` URL or a file path. */
    private fun load(context: Context, pool: SoundPool, path: String): Int {
        if (path.startsWith(ASSET_PREFIX)) {
            val name = path.removePrefix(ASSET_PREFIX)
            return try {
                context.assets.openFd(name).use { pool.load(it, 1) }
            } catch (_: FileNotFoundException) {
                // Compressed in the APK: openFd needs a stored entry, so copy it out first.
                val file = File(context.cacheDir, "masamune_sound_effect/$name")
                file.parentFile?.mkdirs()
                context.assets.open(name).use { input -> file.outputStream().use { input.copyTo(it) } }
                pool.load(file.absolutePath, 1)
            }
        }
        val file = File(path.removePrefix("file://"))
        if (!file.exists()) throw FileNotFoundException("sound file not found: $path")
        return pool.load(file.absolutePath, 1)
    }
}
