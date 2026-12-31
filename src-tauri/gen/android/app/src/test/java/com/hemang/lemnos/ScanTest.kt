package com.hemang.lemnos

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ScanTest {
  @Test
  fun onlyLemnosPairingLinksAreAccepted() {
    assertEquals("lemnos://pair?v=1&s=1", Scan.link("lemnos://pair?v=1&s=1"))
    assertNull(Scan.link("https://example.com/pair#secret"))
    assertNull(Scan.link("lemnos://open"))
    assertNull(Scan.link(" lemnos://pair?v=1"))
    assertNull(Scan.link(null))
  }

  @Test
  fun eachFailureHasItsOwnSentence() {
    assertEquals("The scanner is still being downloaded. Try again in a moment, or type the code.", Scan.failure(200))
    assertEquals("The scanner is still being downloaded. Try again in a moment, or type the code.", Scan.failure(14))
    assertEquals("Scanning was cancelled.", Scan.failure(201))
    assertEquals("Google Play services needs an update before it can scan. Type the code instead.", Scan.failure(207))
    assertEquals("The camera could not scan. Type the code instead.", Scan.failure(205))
  }
}
