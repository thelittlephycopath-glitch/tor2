package org.torproject.vpn.utils

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.PersistableBundle

/**
 * Copies diagnostics to the clipboard without leaving a long-lived trace.
 *
 * The clip is marked sensitive where the platform supports it, so it is not previewed on the
 * lock screen or in clipboard overlays, and it is cleared after [DEFAULT_CLEAR_AFTER_MILLIS] if
 * the clipboard still holds the copied text. A clip replaced by the user or another app is never
 * touched.
 */
object SensitiveClipboard {
    const val DEFAULT_CLEAR_AFTER_MILLIS = 60_000L

    /** Most recent text copied through this helper; memory only, never persisted. */
    private var lastCopied: String? = null

    fun copy(
        context: Context,
        label: String,
        text: String,
        clearAfterMillis: Long = DEFAULT_CLEAR_AFTER_MILLIS
    ) {
        val clipboard = context.getSystemService(ClipboardManager::class.java) ?: return
        val clip = ClipData.newPlainText(label, text)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            clip.description.extras = PersistableBundle().apply {
                putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true)
            }
        }
        clipboard.setPrimaryClip(clip)
        lastCopied = text
        Handler(Looper.getMainLooper()).postDelayed({
            val current = clipboard.primaryClip
            val currentText = current?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.text
            if (currentText == text) {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                    clipboard.clearPrimaryClip()
                } else {
                    clipboard.setPrimaryClip(ClipData.newPlainText("", ""))
                }
            }
        }, clearAfterMillis)
    }

    /**
     * Clears the clipboard immediately if it still holds text copied through this helper.
     *
     * A clip that the user or another app replaced is never touched.
     */
    fun clearNowIfOwned(context: Context) {
        val owned = lastCopied ?: return
        lastCopied = null
        val clipboard = context.getSystemService(ClipboardManager::class.java) ?: return
        val current = clipboard.primaryClip
        val currentText = current?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.text
        if (currentText != owned) return
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            clipboard.clearPrimaryClip()
        } else {
            clipboard.setPrimaryClip(ClipData.newPlainText("", ""))
        }
    }
}
