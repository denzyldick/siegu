package io.denzyl.siegu

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.Settings
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

object PermissionCallback {
    var pendingCamera: ((Boolean) -> Unit)? = null
    var pendingGroup: ((Map<String, Boolean>) -> Unit)? = null
}

/**
 * Runtime permissions are only ever requested from the onboarding UI, after
 * the user has read why Siegu needs each one and tapped Allow. Nothing in
 * here (or in MainActivity) prompts on launch.
 *
 * Groups mirror the onboarding cards:
 *  - media: photos + videos (essential, the library itself)
 *  - allFiles: "All files access" settings toggle (essential for scanning
 *    folders outside the media store; opened in Settings, not a dialog)
 *  - notifications: scan/sync status (optional)
 *  - mediaLocation: GPS tags inside photos for the map (optional)
 *  - camera: QR pairing (optional)
 *  - nearbyWifi: finding other Siegu devices for sync (optional)
 */
@TauriPlugin
class PermissionPlugin(private val activity: Activity) : Plugin(activity) {

    private fun groupPermissions(group: String): List<String> = when (group) {
        "media" -> if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            listOf(Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VIDEO)
        } else {
            listOf(Manifest.permission.READ_EXTERNAL_STORAGE)
        }
        "notifications" -> if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            listOf(Manifest.permission.POST_NOTIFICATIONS)
        } else {
            emptyList()
        }
        "mediaLocation" -> if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            listOf(Manifest.permission.ACCESS_MEDIA_LOCATION)
        } else {
            emptyList()
        }
        "camera" -> listOf(Manifest.permission.CAMERA)
        "nearbyWifi" -> if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            listOf(Manifest.permission.NEARBY_WIFI_DEVICES)
        } else {
            emptyList()
        }
        else -> emptyList()
    }

    private fun isGranted(group: String): Boolean {
        if (group == "allFiles") {
            return Build.VERSION.SDK_INT < Build.VERSION_CODES.R ||
                Environment.isExternalStorageManager()
        }
        return groupPermissions(group).all {
            ContextCompat.checkSelfPermission(activity, it) == PackageManager.PERMISSION_GRANTED
        }
    }

    private fun statusObject(): JSObject = JSObject().apply {
        put("media", isGranted("media"))
        put("allFiles", isGranted("allFiles"))
        put("notifications", isGranted("notifications"))
        put("mediaLocation", isGranted("mediaLocation"))
        put("camera", isGranted("camera"))
        put("nearbyWifi", isGranted("nearbyWifi"))
        put("sdk", Build.VERSION.SDK_INT)
    }

    @Command
    override fun checkPermissions(invoke: Invoke) {
        invoke.resolve(statusObject())
    }

    @Command
    fun requestPermission(invoke: Invoke) {
        val group = invoke.getArgs().getString("group") ?: ""
        if (group == "allFiles") {
            openAllFilesSettings()
            // The toggle lives in Settings; the UI re-checks on return.
            invoke.resolve(statusObject())
            return
        }
        val missing = groupPermissions(group).filter {
            ContextCompat.checkSelfPermission(activity, it) != PackageManager.PERMISSION_GRANTED
        }
        if (missing.isEmpty()) {
            invoke.resolve(statusObject())
            return
        }
        PermissionCallback.pendingGroup = { invoke.resolve(statusObject()) }
        ActivityCompat.requestPermissions(activity, missing.toTypedArray(), REQUEST_CODE)
    }

    @Command
    fun openSettings(invoke: Invoke) {
        val group = invoke.getArgs().getString("group") ?: ""
        if (group == "allFiles") {
            openAllFilesSettings()
        } else {
            try {
                activity.startActivity(
                    Intent(
                        Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                        Uri.parse("package:${activity.packageName}")
                    )
                )
            } catch (e: Exception) {
                android.util.Log.w("siegu", "Failed to open app settings", e)
            }
        }
        invoke.resolve(statusObject())
    }

    private fun openAllFilesSettings() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return
        try {
            activity.startActivity(
                Intent(
                    Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                    Uri.parse("package:${activity.packageName}")
                )
            )
        } catch (e: Exception) {
            try {
                activity.startActivity(Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION))
            } catch (e2: Exception) {
                android.util.Log.w("siegu", "Failed to open all-files settings", e2)
            }
        }
    }

    @Command
    fun requestCamera(invoke: Invoke) {
        if (ContextCompat.checkSelfPermission(activity, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
            invoke.resolve(JSObject().apply { put("granted", true) })
            return
        }
        PermissionCallback.pendingCamera = { granted ->
            invoke.resolve(JSObject().apply { put("granted", granted) })
        }
        ActivityCompat.requestPermissions(activity, arrayOf(Manifest.permission.CAMERA), 456)
    }

    companion object {
        const val REQUEST_CODE = 457
    }
}
