package com.hemang.lemnos

import android.content.Context
import android.os.Build
import android.provider.Settings

/** What the phone calls itself, apart from Android so it can be tested. */
object DeviceName {
  /** The name of this phone, read from Android. */
  fun read(context: Context): String {
    val resolver = context.contentResolver
    val chosen = Settings.Global.getString(resolver, Settings.Global.DEVICE_NAME)
    // Readable without a permission only on some phones; others refuse, and that is fine.
    val bluetooth = runCatching { Settings.Secure.getString(resolver, "bluetooth_name") }.getOrNull()
    return of(chosen, bluetooth, Build.MANUFACTURER, Build.MODEL)
  }

  /** The name its owner chose, else its Bluetooth name, else who made it and which model. */
  fun of(chosen: String?, bluetooth: String?, manufacturer: String, model: String): String {
    chosen?.takeIf { it.isNotBlank() }?.let { return it }
    bluetooth?.takeIf { it.isNotBlank() }?.let { return it }
    if (manufacturer.isBlank() || model.startsWith(manufacturer, ignoreCase = true)) return model
    return "${manufacturer.replaceFirstChar { it.uppercase() }} $model"
  }
}
