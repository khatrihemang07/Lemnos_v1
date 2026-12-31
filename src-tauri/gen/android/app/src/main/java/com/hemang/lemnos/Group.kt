package com.hemang.lemnos

/** What the notice over several chats' says. */
object Group {
  private const val NAMED = 5

  data class Child(val chat: String, val line: String, val at: Long)

  /** Those up once [posted] is there and [gone] is not, oldest first. */
  fun after(up: List<Child>, posted: Child?, gone: String?): List<Child> =
    (up.filter { it.chat != posted?.chat && it.chat != gone } + listOfNotNull(posted)).sortedBy { it.at }

  enum class Over { CANCEL, POST, LEAVE }

  /**
   * What becomes of the notice over the group with [count] chats' left, [up] if it is there now.
   * Taken down with a chat's still there, Android takes that one too: so only at none. For one
   * alone none is made, and one that is there is brought up to date.
   */
  fun over(count: Int, up: Boolean): Over = when {
    count == 0 -> Over.CANCEL
    count > 1 || up -> Over.POST
    else -> Over.LEAVE
  }

  fun heading(count: Int) = if (count == 1) "1 chat has news" else "$count chats have news"

  /** The newest few, by name. */
  fun named(children: List<Child>): List<String> = children.takeLast(NAMED).reversed().map { it.line }

  /** The others, counted. */
  fun rest(count: Int, children: List<Child>): String? {
    val more = count - named(children).size
    return if (more > 0) "+$more more" else null
  }
}
