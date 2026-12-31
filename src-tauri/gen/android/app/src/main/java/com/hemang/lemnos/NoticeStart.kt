package com.hemang.lemnos

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/** Listens again after the phone restarts or Lemnos is updated, if it was listening before. */
class NoticeStart : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    val started = intent.action == Intent.ACTION_BOOT_COMPLETED ||
      intent.action == Intent.ACTION_MY_PACKAGE_REPLACED
    if (started && Notices.wanted(context)) Notices.start(context)
  }
}
