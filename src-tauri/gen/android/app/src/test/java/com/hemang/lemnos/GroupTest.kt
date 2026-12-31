package com.hemang.lemnos

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class GroupTest {
  private fun child(n: Int) = Group.Child("c$n", "Chat $n: Done", n.toLong())

  @Test
  fun aChatsNewNoticeTakesOnlyItsOwnPlace() {
    val up = listOf(child(1), child(2), child(3))
    val after = Group.after(up, Group.Child("c1", "Chat 1: Failed", 9), "c3")
    assertEquals(listOf("c2", "c1"), after.map { it.chat })
  }

  @Test
  fun theNewestAreNamedAndTheRestCounted() {
    val up = (1..8).map { child(it) }
    assertEquals(5, Group.named(up).size)
    assertEquals("Chat 8: Done", Group.named(up).first())
    assertEquals("+3 more", Group.rest(8, up))
    assertNull(Group.rest(2, up.take(2)))
  }

  // Android takes a group's last notice along with its summary.
  @Test
  fun theSummaryGoesOnlyWhenNoChatsNoticeIsLeft() {
    assertEquals(Group.Over.CANCEL, Group.over(0, true))
    assertEquals(Group.Over.CANCEL, Group.over(0, false))
    assertEquals(Group.Over.POST, Group.over(1, true))
    assertEquals(Group.Over.LEAVE, Group.over(1, false))
    assertEquals(Group.Over.POST, Group.over(2, false))
    assertEquals("1 chat has news", Group.heading(1))
  }

  @Test
  fun aTickThatDidNotComeIsAPause() {
    assertFalse(Pause.held(Pause.TICK + 5_000))
    assertTrue(Pause.held(10 * 60_000))
    assertTrue(Pause.gap(10 * 60_000))
    assertTrue(Pause.covers(100, 200, 150))
    assertFalse(Pause.covers(100, 200, 250))
  }
}
