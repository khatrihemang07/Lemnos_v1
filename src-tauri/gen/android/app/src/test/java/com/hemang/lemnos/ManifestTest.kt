package com.hemang.lemnos

import java.io.File
import org.junit.Assert.assertTrue
import org.junit.Test

class ManifestTest {
  // A change not named here makes the activity again: the page loads afresh and opens on Home.
  @Test
  fun aChangeOfTextOrDisplayKeepsTheActivity() {
    // Unit tests run in the module's own folder.
    val manifest = File("src/main/AndroidManifest.xml").readText()
    val kept = Regex("android:configChanges=\"([^\"]*)\"").find(manifest)!!.groupValues[1].split("|")
    for (change in listOf("fontScale", "fontWeightAdjustment", "density", "layoutDirection")) {
      assertTrue(change, change in kept)
    }
  }

  // Android stops a service of another kind after some hours, or refuses to start this one
  // without a permission of its list.
  @Test
  fun theListeningServiceIsOfTheKindWithoutATimeLimit() {
    val manifest = File("src/main/AndroidManifest.xml").readText()
    assertTrue("foregroundServiceType=\"connectedDevice\"" in manifest)
    for (permission in listOf("FOREGROUND_SERVICE_CONNECTED_DEVICE", "CHANGE_NETWORK_STATE", "POST_NOTIFICATIONS")) {
      assertTrue(permission, "android.permission.$permission\"" in manifest)
    }
  }
}
