package com.hemang.lemnos

import org.junit.Assert.assertEquals
import org.junit.Test

class PermissionTest {
  @Test
  fun androidThirteenIsAskedOnce() {
    assertEquals("prompt", Permission.of(enabled = false, sdk = 33, asked = false))
    assertEquals("denied", Permission.of(enabled = false, sdk = 36, asked = true))
    assertEquals("granted", Permission.of(enabled = true, sdk = 36, asked = true))
  }

  @Test
  fun olderPhonesHaveNothingToAsk() {
    assertEquals("granted", Permission.of(enabled = true, sdk = 26, asked = false))
    assertEquals("denied", Permission.of(enabled = false, sdk = 32, asked = false))
  }
}
