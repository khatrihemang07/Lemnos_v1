package com.hemang.lemnos

/** What the notice over several chats' says. */
object Group {
  private const val NAMED = 5

  data class Child(val chat: String, val line: String, val at: Long)

  /** Those up once [posted] is there and [gone] is not, oldest first. */
  fun after(up: List<Child>, posted: Child?, gone: String?): List<Child> =
    (up.filter { it.chat != posted?.chat && it.chat != gone } + listOfNotNull(posted)).sortedBy { it.at }

  fun heading(count: Int) = "$count chats have news"

  /** The newest few, by name. */
  fun named(children: List<Child>): List<String> = children.takeLast(NAMED).reversed().map { it.line }

  /** The others, counted. */
  fun rest(count: Int, children: List<Child>): String? {
    val more = count - named(children).size
    return if (more > 0) "+$more more" else null
  }
}
