// Simulates the PC, the network and the phone's audio callback in virtual time.
#include "../ios/core/TunnelCore.h"

#include <cmath>
#include <cstdio>
#include <cstring>
#include <queue>
#include <random>
#include <vector>

static int failures = 0;
#define CHECK(c) do { if (!(c)) { std::printf("    FAILED line %d: %s\n", __LINE__, #c); failures++; } } while (0)

constexpr double kPi = 3.14159265358979;
struct Net { double base = 1, jitter = 2, spikeEvery = 0, spike = 0, loss = 0, driftPpm = 0; uint32_t packet = 480; };
struct Datagram { double at; std::vector<uint8_t> bytes; bool operator<(const Datagram &o) const { return at > o.at; } };
struct Result { TCStats stats; double maxStep = 0, peak = 0; uint32_t underrunsLate = 0; };

static std::vector<uint8_t> audio(uint32_t rate, double time, uint64_t pos, uint32_t n, double amp = 0.25) {
  std::vector<uint8_t> b(24 + n * 4);
  uint32_t kind = 0;
  std::memcpy(&b[0], &kind, 4); std::memcpy(&b[4], &rate, 4); std::memcpy(&b[8], &time, 8); std::memcpy(&b[16], &pos, 8);
  for (uint32_t i = 0; i < n; i++) {
    int16_t s = int16_t(amp * 32767 * std::sin(double(pos + i) * 2 * kPi * 440 / rate));
    std::memcpy(&b[24 + i * 4], &s, 2); std::memcpy(&b[26 + i * 4], &s, 2);
  }
  return b;
}

static Result simulate(Net net, double seconds, uint32_t callback = 128, uint32_t rate = 48000) {
  TunnelCore *core = tc_create();
  std::mt19937 rng(7);
  std::uniform_real_distribution<double> uni(0, 1);
  std::priority_queue<Datagram> wire;
  const double pcOffset = 123456, end = seconds * 1000, perMs = rate / 1000.0 * (1 + net.driftPpm / 1e6);
  double nextPacket = 0, nextCall = 0.7, nextPing = 0, lastArrival = 0, previous = 0;
  uint64_t pos = 1000;
  Result r;
  std::vector<float> l(callback), rr(callback);
  bool any = false;
  while (nextCall < end) {
    const double t = std::min({nextPacket, nextCall, nextPing, wire.empty() ? 1e18 : wire.top().at});
    if (!wire.empty() && wire.top().at == t) {
      tc_receive(core, wire.top().bytes.data(), uint32_t(wire.top().bytes.size()), t);
      wire.pop();
    } else if (t == nextPing) {
      std::vector<uint8_t> b(24); uint32_t kind = 1; double pc = t + 1 + pcOffset;
      std::memcpy(&b[0], &kind, 4); std::memcpy(&b[8], &pc, 8); std::memcpy(&b[16], &t, 8);
      wire.push({t + 2, b});
      nextPing += 250;
    } else if (t == nextPacket) {
      double delay = net.base + uni(rng) * net.jitter;
      if (net.spikeEvery > 0 && std::fmod(t, net.spikeEvery) < 10) delay += net.spike;
      // Wi-Fi keeps packets in order.
      const double arrival = lastArrival = std::max(lastArrival + 0.01, t + delay);
      for (uint32_t done = 0; done < net.packet; done += 240) {
        const uint32_t n = std::min(240u, net.packet - done);
        if (uni(rng) >= net.loss) wire.push({arrival + done * 1e-5, audio(rate, t + pcOffset, pos + done, n)});
      }
      pos += net.packet;
      nextPacket += net.packet / perMs;
    } else {
      tc_render(core, l.data(), rr.data(), callback);
      if (t > end / 2 && !any) { any = true; TCStats s; tc_stats(core, t, &s); r.underrunsLate = s.underruns; }
      for (uint32_t i = 0; i < callback; i++) {
        r.maxStep = std::max(r.maxStep, std::fabs(l[i] - previous)); previous = l[i];
        r.peak = std::max(r.peak, double(std::fabs(l[i])));
        if (l[i] != rr[i]) CHECK(!"channels differ");
      }
      nextCall += callback * 1000.0 / rate;
    }
  }
  tc_stats(core, nextCall, &r.stats);
  r.underrunsLate = r.stats.underruns - r.underrunsLate;
  tc_destroy(core);
  return r;
}

static Result report(const char *name, Net net, double seconds, uint32_t cb = 128, uint32_t rate = 48000) {
  Result r = simulate(net, seconds, cb, rate);
  std::printf("%-34s latency %5.1f  buffer %5.1f  jitter %4.1f  underruns %u (2nd half %u)  lost %u  max step %.4f\n", name,
              r.stats.latencyMs, r.stats.bufferMs, r.stats.jitterMs, r.stats.underruns, r.underrunsLate, r.stats.lostFrames, r.maxStep);
  return r;
}

int main() {
  // A 440 Hz tone at 0.25 moves at most 0.0144 per sample; a click moves more.
  const double smooth = 0.0147;
  Result r = report("10 ms packets", {}, 60);
  CHECK(r.stats.underruns == 0 && r.maxStep < smooth && r.stats.latencyMs < 18 && r.stats.latencyMs > 4 && r.stats.jitterMs < 2.5);
  CHECK(std::fabs(r.peak - 0.25) < 0.003);
  CHECK(std::fabs(r.stats.rttMs - 2) < 0.01);
  Net small; small.packet = 128;
  r = report("2.67 ms packets", small, 60);
  CHECK(r.stats.underruns == 0 && r.maxStep < smooth && r.stats.latencyMs < 11);
  for (double ppm : {300.0, -300.0}) {
    Net n; n.driftPpm = ppm;
    r = report(ppm > 0 ? "PC clock fast 300 ppm" : "PC clock slow 300 ppm", n, 120);
    CHECK(r.stats.underruns == 0 && r.maxStep < smooth && r.stats.bufferMs < 18);
  }
  r = report("large callback (1024)", {}, 60, 1024);
  CHECK(r.underrunsLate == 0 && r.maxStep < smooth);
  r = report("44.1 kHz stream", {}, 30, 128, 44100);
  CHECK(r.stats.underruns == 0);
  Net bad; bad.jitter = 15;
  r = report("bad jitter 15 ms", bad, 120);
  CHECK(r.stats.underruns <= 6 && r.underrunsLate <= 1 && r.maxStep < 0.02);
  Net spikes; spikes.spikeEvery = 2000; spikes.spike = 40;
  r = report("40 ms spike every 2 s", spikes, 120);
  CHECK(r.stats.underruns <= 10 && r.underrunsLate <= 1 && r.maxStep < 0.02);
  Net lossy; lossy.loss = 0.01;
  r = report("1 % loss", lossy, 60);
  CHECK(r.stats.lostFrames > 0 && r.maxStep < 0.02);

  // Restarted PC program: positions start over; junk is rejected.
  TunnelCore *core = tc_create();
  float l[128], rr[128];
  auto play = [&](uint64_t from, int packets) {
    double peak = 0;
    for (int i = 0; i < packets; i++) {
      auto b = audio(48000, i * 2.67, from + i * 128, 128);
      CHECK(tc_receive(core, b.data(), uint32_t(b.size()), i * 2.67) == 1);
      tc_render(core, l, rr, 128);
      peak = std::max(peak, double(std::fabs(l[64])));
    }
    return peak;
  };
  CHECK(play(5000000, 200) > 0.2);
  CHECK(play(0, 200) > 0.2);
  CHECK(std::fabs(tc_take_level(core) - 0.25f) < 0.01f);
  CHECK(tc_take_level(core) == 0);
  auto b = audio(48000, 0, 0, 128);
  CHECK(tc_receive(core, b.data(), 3, 0) == 0);
  CHECK(tc_receive(core, b.data(), 24, 0) == 0);
  CHECK(tc_receive(core, b.data(), uint32_t(b.size() - 1), 0) == 0);
  b = audio(1, 0, 0, 128);
  CHECK(tc_receive(core, b.data(), uint32_t(b.size()), 0) == 0);
  b = audio(48000, 0, ~0ull - 1000, 128);
  CHECK(tc_receive(core, b.data(), uint32_t(b.size()), 0) == 0);
  // Output paused for longer than the ring: resumes near the live edge.
  for (int i = 0; i < 2000; i++) { b = audio(48000, i * 2.67, 200 * 128 + i * 128, 128); tc_receive(core, b.data(), uint32_t(b.size()), i * 2.67); }
  tc_render(core, l, rr, 128); tc_render(core, l, rr, 128);
  TCStats s; tc_stats(core, 0, &s);
  CHECK(s.bufferMs < 30);
  uint8_t ping[TC_PING_SIZE];
  tc_make_ping(0x0102030405060708ull, 1.5, ping);
  CHECK(std::memcmp(ping, "ATP1\1\2\3\4\5\6\7\10", 12) == 0);
  tc_destroy(core);

  std::printf(failures ? "%d FAILED\n" : "all core tests passed\n", failures);
  return failures != 0;
}
