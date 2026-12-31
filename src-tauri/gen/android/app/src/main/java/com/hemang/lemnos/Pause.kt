package com.hemang.lemnos

/**
 * Whether the phone held Lemnos back, told from the service's own tick. The tick is due every
 * [TICK] of the clock that stands while the processor sleeps.
 */
object Pause {
  const val TICK = 30_000L
  private const val LATE = 2 * 60_000L

  /** A gap worth keeping, by the clock that runs also while the processor sleeps. */
  fun gap(elapsed: Long) = elapsed - TICK >= LATE

  /** The processor was awake and the tick still did not come: the app was frozen. */
  fun held(uptime: Long) = uptime - TICK >= LATE

  /** Whether a run that ended at [ended] did so while nothing ticked. */
  fun covers(from: Long, to: Long, ended: Long) = ended in from..to
}
