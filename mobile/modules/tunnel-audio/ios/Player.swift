import AVFoundation

/// Plays the core's output. All methods must be called on `queue`.
final class Player: @unchecked Sendable {
  let queue = DispatchQueue(label: "tunnel-audio.player", qos: .userInteractive)
  /// Called on `queue` when the system or unplugged headphones stop the sound.
  var onPaused: (() -> Void)?

  private let core: Core
  private let session = AVAudioSession.sharedInstance()
  private var engine: AVAudioEngine?
  private var rate = 0.0
  private var wanted = false
  private var observers: [NSObjectProtocol] = []

  init(core: Core) {
    self.core = core
  }

  func start() throws {
    wanted = true
    observe()
    try session.setCategory(.playback, mode: .default)
    try open()
  }

  func stop() {
    wanted = false
    observers.forEach { NotificationCenter.default.removeObserver($0) }
    observers = []
    close()
    try? session.setActive(false, options: .notifyOthersOnDeactivation)
  }

  func pause() {
    wanted = false
    close()
    onPaused?()
  }

  func resume() throws {
    wanted = true
    try open()
  }

  var isPaused: Bool {
    return !wanted
  }

  /// Follows the PC when it switches to a device with another sample rate.
  func matchStreamRate() {
    if wanted, core.rate > 0, core.rate != rate {
      reopen()
    }
  }

  /// Delay after the core hands over the sound, including Bluetooth as iOS reports it.
  var outputLatencyMs: Double {
    return (session.outputLatency + session.ioBufferDuration) * 1000
  }

  var outputName: String {
    return session.currentRoute.outputs.first?.portName ?? ""
  }

  var outputKind: String {
    switch session.currentRoute.outputs.first?.portType {
    case .builtInSpeaker?, .builtInReceiver?:
      return "speaker"
    case .bluetoothA2DP?, .bluetoothLE?, .bluetoothHFP?:
      return "bluetooth"
    case .headphones?:
      return "headphones"
    default:
      return "other"
    }
  }

  private func open() throws {
    close()
    let rate = core.rate > 0 ? core.rate : 48_000
    guard let format = AVAudioFormat(standardFormatWithSampleRate: rate, channels: 2) else {
      return
    }
    // Requests only; iOS picks the closest values the hardware supports.
    try? session.setPreferredSampleRate(rate)
    try? session.setPreferredIOBufferDuration(128 / rate)
    try session.setActive(true)

    let core = self.core
    let source = AVAudioSourceNode(format: format) { _, _, frames, buffers in
      let channels = UnsafeMutableAudioBufferListPointer(buffers)
      guard channels.count == 2,
        let left = channels[0].mData?.assumingMemoryBound(to: Float.self),
        let right = channels[1].mData?.assumingMemoryBound(to: Float.self)
      else {
        return kAudioUnitErr_FormatNotSupported
      }
      tc_render(core.pointer, left, right, frames)
      return noErr
    }
    let engine = AVAudioEngine()
    engine.attach(source)
    engine.connect(source, to: engine.mainMixerNode, format: format)
    engine.prepare()
    try engine.start()
    self.engine = engine
    self.rate = rate
  }

  private func close() {
    engine?.stop()
    engine = nil
  }

  private func reopen() {
    do {
      try open()
    } catch {
      pause()
    }
  }

  private func observe() {
    guard observers.isEmpty else {
      return
    }
    on(AVAudioSession.interruptionNotification) { player, info in
      guard let raw = info[AVAudioSessionInterruptionTypeKey] as? UInt,
        let type = AVAudioSession.InterruptionType(rawValue: raw)
      else {
        return
      }
      if type == .began {
        player.close()
      } else if player.wanted {
        player.reopen()
      }
    }
    on(AVAudioSession.routeChangeNotification) { player, info in
      let raw = info[AVAudioSessionRouteChangeReasonKey] as? UInt
      if raw == AVAudioSession.RouteChangeReason.oldDeviceUnavailable.rawValue, player.wanted {
        player.pause() // do not continue on the loudspeaker
      }
    }
    on(.AVAudioEngineConfigurationChange) { player, _ in
      if player.wanted, let engine = player.engine, !engine.isRunning {
        player.reopen()
      }
    }
    on(AVAudioSession.mediaServicesWereResetNotification) { player, _ in
      if player.wanted {
        try? player.session.setCategory(.playback, mode: .default)
        player.reopen()
      }
    }
  }

  private func on(_ name: Notification.Name, _ handler: @escaping (Player, [AnyHashable: Any]) -> Void) {
    observers.append(
      NotificationCenter.default.addObserver(forName: name, object: nil, queue: nil) { [weak self] note in
        guard let self else {
          return
        }
        let info = note.userInfo ?? [:]
        self.queue.async { handler(self, info) }
      })
  }
}
