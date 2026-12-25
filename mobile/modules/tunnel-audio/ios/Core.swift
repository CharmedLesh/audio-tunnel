import Foundation

/// Owns the C++ core, so it outlives every thread that still uses it.
final class Core: @unchecked Sendable {
  let pointer: OpaquePointer = tc_create()

  deinit {
    tc_destroy(pointer)
  }

  /// Milliseconds on a clock that keeps an even pace.
  static func now() -> Double {
    return Double(clock_gettime_nsec_np(CLOCK_UPTIME_RAW)) / 1_000_000
  }

  var rate: Double {
    return Double(tc_rate(pointer))
  }

  func stats() -> TCStats {
    var stats = TCStats()
    tc_stats(pointer, Core.now(), &stats)
    return stats
  }
}
