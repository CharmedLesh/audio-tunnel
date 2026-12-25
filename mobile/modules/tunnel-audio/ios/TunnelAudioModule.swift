import ExpoModulesCore
import UIKit

public final class TunnelAudioModule: Module {
  private struct Connection {
    let core: Core
    let receiver: Receiver
    let player: Player
    let timer: DispatchSourceTimer
  }

  private let lock = NSLock()
  private var connection: Connection?

  public func definition() -> ModuleDefinition {
    Name("TunnelAudio")

    Events("onPaused")

    AsyncFunction("start") { (host: String, port: Int, key: String) in
      try self.start(host: host, port: port, key: key)
    }

    AsyncFunction("stop") {
      self.stop()
    }

    AsyncFunction("pause") {
      if let player = self.current()?.player {
        player.queue.sync { player.pause() }
      }
    }

    AsyncFunction("resume") {
      if let player = self.current()?.player {
        try player.queue.sync { try player.resume() }
      }
    }

    Function("takeLevel") { () -> Double in
      guard let core = self.current()?.core else {
        return 0
      }
      return Double(tc_take_level(core.pointer))
    }

    AsyncFunction("getStats") { () -> [String: Any]? in
      guard let connection = self.current() else {
        return nil
      }
      let stats = connection.core.stats()
      let player = connection.player
      let (outputMs, output, kind) = player.queue.sync {
        (player.outputLatencyMs, player.outputName, player.outputKind)
      }
      return [
        "rttMs": stats.rttMs,
        "jitterMs": stats.jitterMs,
        "bufferMs": stats.bufferMs,
        "latencyMs": stats.latencyMs < 0 ? -1 : stats.latencyMs + outputMs,
        "sinceAudioMs": stats.sinceAudioMs,
        "underruns": Int(stats.underruns),
        "lostFrames": Int(stats.lostFrames),
        "outputMs": outputMs,
        "output": output,
        "outputKind": kind
      ]
    }

    OnDestroy {
      self.stop()
    }
  }

  private func current() -> Connection? {
    lock.lock()
    defer { lock.unlock() }
    return connection
  }

  private func start(host: String, port: Int, key: String) throws {
    stop()
    let core = Core()
    guard let port = UInt16(exactly: port), let key = UInt64(key, radix: 16),
      let receiver = Receiver(core: core, host: host, port: port, key: key)
    else {
      throw InvalidLinkException()
    }
    let player = Player(core: core)
    player.onPaused = { [weak self] in
      self?.sendEvent("onPaused")
    }
    do {
      try player.queue.sync { try player.start() }
    } catch {
      player.queue.sync { player.stop() }
      throw error
    }
    receiver.start()

    let timer = DispatchSource.makeTimerSource(queue: player.queue)
    timer.schedule(deadline: .now() + 0.25, repeating: 0.25)
    let name = DispatchQueue.main.sync { UIDevice.current.name }
    var ticks = 0
    timer.setEventHandler { [weak player] in
      guard let player else {
        return
      }
      player.matchStreamRate()
      ticks += 1
      if ticks % 2 == 0 {
        receiver.report(Self.report(name: name, core: core, player: player))
      }
    }
    timer.resume()

    lock.lock()
    connection = Connection(core: core, receiver: receiver, player: player, timer: timer)
    lock.unlock()
  }

  /// The statistics that the PC shows. Call on the player's queue.
  private static func report(name: String, core: Core, player: Player) -> Data {
    let stats = core.stats()
    let outputMs = player.outputLatencyMs
    let report: [String: Any] = [
      "name": String(name.prefix(60)),
      "paused": player.isPaused,
      "latencyMs": stats.latencyMs < 0 ? -1 : stats.latencyMs + outputMs,
      "rttMs": stats.rttMs,
      "jitterMs": stats.jitterMs,
      "bufferMs": stats.bufferMs,
      "outputMs": outputMs,
      "underruns": Int(stats.underruns),
      "lostMs": core.rate > 0 ? Double(stats.lostFrames) * 1000 / core.rate : 0,
      "output": String(player.outputName.prefix(60)),
      "outputKind": player.outputKind
    ]
    return (try? JSONSerialization.data(withJSONObject: report)) ?? Data()
  }

  private func stop() {
    lock.lock()
    let old = connection
    connection = nil
    lock.unlock()
    if let old {
      old.timer.cancel()
      old.receiver.stop()
      old.player.queue.sync { old.player.stop() }
    }
  }
}

final class InvalidLinkException: Exception, @unchecked Sendable {
  override var reason: String {
    "The link does not contain a valid PC address and key"
  }
}
