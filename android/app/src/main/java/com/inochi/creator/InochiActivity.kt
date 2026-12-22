package com.inochi.creator

import android.app.Activity
import android.app.NativeActivity
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns

class InochiActivity : NativeActivity() {
    companion object {
        init {
            System.loadLibrary("inochi_creator_android")
        }

        private const val REQ_SAVE_FILE = 2001
    }

    private var pendingSaveBytes: ByteArray? = null

    external fun nativeOnFileOpened(requestCode: Int, name: String, data: ByteArray)
    external fun nativeOnFileSaved(ok: Boolean, message: String)

    @Suppress("unused")
    fun openFilePicker(requestCode: Int, mimeType: String) {
        runOnUiThread {
            val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE)
                type = mimeType
            }
            @Suppress("DEPRECATION")
            startActivityForResult(intent, requestCode)
        }
    }

    @Suppress("unused")
    fun saveFilePicker(suggestedName: String, mimeType: String, data: ByteArray) {
        pendingSaveBytes = data
        runOnUiThread {
            val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE)
                type = mimeType
                putExtra(Intent.EXTRA_TITLE, suggestedName)
            }
            @Suppress("DEPRECATION")
            startActivityForResult(intent, REQ_SAVE_FILE)
        }
    }

    @Suppress("OVERRIDE_DEPRECATION")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (resultCode != Activity.RESULT_OK || data?.data == null) {
            if (requestCode == REQ_SAVE_FILE) {
                pendingSaveBytes = null
                nativeOnFileSaved(false, "Cancelled")
            }
            return
        }

        val uri: Uri = data.data!!
        if (requestCode == REQ_SAVE_FILE) {
            val bytes = pendingSaveBytes ?: ByteArray(0)
            pendingSaveBytes = null
            try {
                contentResolver.openOutputStream(uri)?.use { out ->
                    out.write(bytes)
                }
                nativeOnFileSaved(true, queryDisplayName(uri))
            } catch (e: Exception) {
                nativeOnFileSaved(false, e.message ?: "Write error")
            }
        } else {
            try {
                val bytes = contentResolver.openInputStream(uri)?.use { it.readBytes() }
                    ?: ByteArray(0)
                nativeOnFileOpened(requestCode, queryDisplayName(uri), bytes)
            } catch (e: Exception) {
                nativeOnFileSaved(false, e.message ?: "Read error")
            }
        }
    }

    private fun queryDisplayName(uri: Uri): String {
        contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (idx >= 0) {
                        return cursor.getString(idx) ?: "file"
                    }
                }
            }
        return uri.lastPathSegment ?: "file"
    }
}
