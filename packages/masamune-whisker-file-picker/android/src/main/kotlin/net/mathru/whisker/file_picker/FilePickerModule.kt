// File picking with the Storage Access Framework. Copies the chosen documents into the cache.

package net.mathru.whisker.file_picker

import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.ComponentActivity
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContract
import androidx.activity.result.contract.ActivityResultContracts
import rs.whisker.runtime.Module
import rs.whisker.runtime.ModuleDefinition
import rs.whisker.runtime.WhiskerModule
import rs.whisker.runtime.WhiskerPromise
import java.io.File
import java.util.UUID
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicInteger

@WhiskerModule
class FilePickerModule : Module() {
    private val counter = AtomicInteger(0)
    private val worker = Executors.newSingleThreadExecutor()

    override fun definition() = ModuleDefinition {
        Name("FilePicker")

        // pickFiles({ multiple, maxBytes }) -> { files: [{ path, name, mime, size }], too_large: [name] }
        AsyncFunction("pickFiles") { args, promise ->
            val json = Bridge.args(args)
            val activity = appContext.currentActivity as? ComponentActivity
            if (activity == null) {
                Bridge.reject(promise, "no activity")
                return@AsyncFunction
            }
            val maxBytes = if (json.isNull("maxBytes")) Long.MAX_VALUE else json.getLong("maxBytes")
            val done = { uris: List<Uri> -> copy(activity, uris, maxBytes, promise) }
            Bridge.onMain {
                try {
                    if (json.optBoolean("multiple", false)) {
                        launch(activity, ActivityResultContracts.OpenMultipleDocuments()) { done(it) }
                    } else {
                        launch(activity, ActivityResultContracts.OpenDocument()) { done(listOfNotNull(it)) }
                    }
                } catch (error: Throwable) {
                    // For example no app on the device can open documents.
                    Bridge.reject(promise, error)
                }
            }
        }
    }

    private fun <O> launch(activity: ComponentActivity, contract: ActivityResultContract<Array<String>, O>, onResult: (O) -> Unit) {
        var launcher: ActivityResultLauncher<Array<String>>? = null
        val key = "masamune_whisker_file_picker_${counter.incrementAndGet()}"
        launcher = activity.activityResultRegistry.register(key, contract) { result ->
            launcher?.unregister()
            onResult(result)
        }
        try {
            launcher.launch(arrayOf("*/*"))
        } catch (error: Throwable) {
            launcher.unregister()
            throw error
        }
    }

    private fun copy(activity: ComponentActivity, uris: List<Uri>, maxBytes: Long, promise: WhiskerPromise) {
        worker.execute {
            val copied = mutableListOf<File>()
            try {
                val resolver = activity.contentResolver
                val directory = File(activity.cacheDir, "masamune_whisker_file_picker").apply { mkdirs() }
                val files = mutableListOf<Map<String, Any?>>()
                val tooLarge = mutableListOf<String>()
                for (uri in uris) {
                    val name = displayName(activity, uri)
                    // The display name comes from another app, so it never becomes part of the path.
                    val target = File(directory, UUID.randomUUID().toString())
                    copied += target
                    val size = resolver.openInputStream(uri).use { input ->
                        if (input == null) throw IllegalStateException("File not found.")
                        target.outputStream().use { output ->
                            val buffer = ByteArray(64 * 1024)
                            var total = 0L
                            while (total <= maxBytes) {
                                val read = input.read(buffer)
                                if (read < 0) break
                                output.write(buffer, 0, read)
                                total += read
                            }
                            total
                        }
                    }
                    if (size > maxBytes) {
                        target.delete()
                        tooLarge += name
                    } else {
                        files += mapOf("path" to target.absolutePath, "name" to name, "mime" to resolver.getType(uri), "size" to size)
                    }
                }
                Bridge.resolve(promise, mapOf("files" to files, "too_large" to tooLarge))
            } catch (error: Throwable) {
                copied.forEach { it.delete() }
                Bridge.reject(promise, error)
            }
        }
    }

    private fun displayName(activity: ComponentActivity, uri: Uri): String {
        val name = activity.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
            if (it.moveToFirst() && !it.isNull(0)) it.getString(0) else null
        }
        return name?.takeIf(String::isNotBlank) ?: uri.lastPathSegment ?: "file"
    }
}
