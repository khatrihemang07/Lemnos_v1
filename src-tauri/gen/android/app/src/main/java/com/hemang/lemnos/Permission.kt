package com.hemang.lemnos

/** Where the permission to show notices stands. Android 13 and later have to be asked once. */
object Permission {
  fun of(enabled: Boolean, sdk: Int, asked: Boolean): String = when {
    enabled -> "granted"
    sdk >= 33 && !asked -> "prompt"
    else -> "denied"
  }
}
