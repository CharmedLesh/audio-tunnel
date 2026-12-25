import Foundation

/// Reads the stream from a UDP socket on its own thread.
final class Receiver: @unchecked Sendable {
  private let core: Core
  private let address: sockaddr_in
  private let key: UInt64
  private let lock = NSLock()
  private var stopped = false
  private var waitingReport: Data?

  /// Returns nil if the host is not an IPv4 address.
  init?(core: Core, host: String, port: UInt16, key: UInt64) {
    var address = sockaddr_in()
    address.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
    address.sin_family = sa_family_t(AF_INET)
    address.sin_port = port.bigEndian
    guard inet_pton(AF_INET, host, &address.sin_addr) == 1 else {
      return nil
    }
    self.core = core
    self.address = address
    self.key = key
  }

  func start() {
    let thread = Thread { self.run() }
    thread.name = "tunnel-audio.receiver"
    thread.qualityOfService = .userInteractive
    thread.start()
  }

  func stop() {
    lock.lock()
    stopped = true
    lock.unlock()
  }

  /// Sends JSON to the PC with the next ping.
  func report(_ json: Data) {
    lock.lock()
    waitingReport = json
    lock.unlock()
  }

  private func takeReport() -> Data? {
    lock.lock()
    defer { lock.unlock() }
    let report = waitingReport
    waitingReport = nil
    return report
  }

  private var isStopped: Bool {
    lock.lock()
    defer { lock.unlock() }
    return stopped
  }

  private func openSocket() -> Int32? {
    let fd = socket(AF_INET, SOCK_DGRAM, 0)
    guard fd >= 0 else {
      return nil
    }
    var service = NET_SERVICE_TYPE_VO
    setsockopt(fd, SOL_SOCKET, SO_NET_SERVICE_TYPE, &service, socklen_t(MemoryLayout.size(ofValue: service)))
    var address = self.address
    // A connected socket only accepts datagrams from the PC.
    let result = withUnsafePointer(to: &address) {
      $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
        connect(fd, $0, socklen_t(MemoryLayout<sockaddr_in>.size))
      }
    }
    guard result == 0, fcntl(fd, F_SETFL, O_NONBLOCK) == 0 else {
      close(fd)
      return nil
    }
    return fd
  }

  private func run() {
    while !isStopped {
      if let fd = openSocket() {
        receive(from: fd)
        close(fd)
      } else {
        Thread.sleep(forTimeInterval: 0.5) // no network yet
      }
    }
  }

  /// Returns when stopped, or when the socket needs to be opened again, for
  /// example after moving to another Wi-Fi network.
  private func receive(from fd: Int32) {
    var buffer = [UInt8](repeating: 0, count: 2048)
    var ping = [UInt8](repeating: 0, count: Int(TC_PING_SIZE))
    var nextPing = 0.0
    var lastData = Core.now()

    while !isStopped {
      var now = Core.now()
      if now >= nextPing {
        tc_make_ping(key, now, &ping)
        // Fails until the user allows local network access; the next ping retries.
        _ = send(fd, ping, ping.count, 0)
        if let report = takeReport() {
          var message = [UInt8](repeating: 0, count: Int(TC_REPORT_HEADER_SIZE))
          tc_make_report_header(key, &message)
          message += report
          _ = send(fd, message, message.count, 0)
        }
        nextPing = now + 250
      }
      if now - lastData > 2000 {
        return
      }

      var descriptor = pollfd(fd: fd, events: Int16(POLLIN), revents: 0)
      _ = poll(&descriptor, 1, Int32(max(1, min(250, nextPing - now))))
      while true {
        let size = recv(fd, &buffer, buffer.count, 0)
        guard size > 0 else {
          if size < 0 && errno != EAGAIN && errno != EINTR {
            // The PC program is not running, or the network is gone.
            Thread.sleep(forTimeInterval: 0.05)
          }
          break
        }
        now = Core.now()
        if tc_receive(core.pointer, buffer, UInt32(size), now) != 0 {
          lastData = now
        }
      }
    }

    var bye = [UInt8](repeating: 0, count: Int(TC_BYE_SIZE))
    tc_make_bye(key, &bye)
    _ = send(fd, bye, bye.count, 0)
  }
}
