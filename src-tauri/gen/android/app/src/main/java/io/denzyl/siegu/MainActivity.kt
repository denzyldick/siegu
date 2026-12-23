package io.denzyl.siegu

import android.content.pm.PackageManager
import android.net.wifi.WifiManager
import android.os.Bundle

class MainActivity : TauriActivity() {
    private var multicastLock: WifiManager.MulticastLock? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        acquireMulticastLock()
        // No permission prompts here. Runtime permissions are requested from
        // the onboarding UI (PermissionPlugin) only after the user reads why
        // Siegu needs each one and taps Allow.
    }

    override fun onStart() {
        super.onStart()
        try {
            SyncForegroundService.start(this)
        } catch (e: Exception) {
            android.util.Log.w("siegu", "Failed to start sync foreground service", e)
        }
    }

    private fun acquireMulticastLock() {
        try {
            val wifi = applicationContext.getSystemService(WIFI_SERVICE) as WifiManager
            multicastLock = wifi.createMulticastLock("siegu-mdns")
            multicastLock?.setReferenceCounted(false)
            multicastLock?.acquire()
        } catch (e: Exception) {
            android.util.Log.w("siegu", "Failed to acquire multicast lock", e)
        }
    }

    override fun onDestroy() {
        multicastLock?.release()
        SyncForegroundService.stop(this)
        super.onDestroy()
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        when (requestCode) {
            456 -> {
                val granted = grantResults.isNotEmpty() && grantResults[0] == PackageManager.PERMISSION_GRANTED
                PermissionCallback.pendingCamera?.invoke(granted)
                PermissionCallback.pendingCamera = null
            }
            PermissionPlugin.REQUEST_CODE -> {
                val results = permissions.indices.associate { i ->
                    permissions[i] to (grantResults.getOrNull(i) == PackageManager.PERMISSION_GRANTED)
                }
                PermissionCallback.pendingGroup?.invoke(results)
                PermissionCallback.pendingGroup = null
            }
        }
    }
}
