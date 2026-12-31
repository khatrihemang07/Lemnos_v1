package com.hemang.lemnos

import java.io.File
import org.junit.Assert.assertTrue
import org.junit.Test

// A notification cannot be built without a phone, so what keeps a title off a locked screen is
// looked for in the source.
class NoticesTest {
  private val source = File("src/main/java/com/hemang/lemnos/Notices.kt").readText()

  @Test
  fun aLockedScreenIsShownOnlyTheState() {
    for (needed in listOf("setVisibility(NotificationCompat.VISIBILITY_PRIVATE)", "setPublicVersion(", "lockscreenVisibility = Notification.VISIBILITY_PRIVATE")) {
      assertTrue(needed, needed in source)
    }
  }
}
