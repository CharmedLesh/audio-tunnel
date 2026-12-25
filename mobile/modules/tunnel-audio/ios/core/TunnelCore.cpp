#include "TunnelCore.h"

#include <algorithm>
#include <atomic>
#include <cmath>
#include <cstring>
#include <memory>

namespace {

constexpr int64_t kCapacity = 1 << 16; // frames, over a second at 48 kHz
constexpr int64_t kMask = kCapacity - 1;
constexpr int kFade = 96;              // frames used to hide a break
constexpr int kPings = 40;
constexpr int kAges = 400;
constexpr uint32_t kMaxFrames = 512;
constexpr double kMinMarginMs = 2;
constexpr double kMaxMarginMs = 80;

template <typename T> T read(const uint8_t *p) {
  T v;
  std::memcpy(&v, p, sizeof v);
  return v;
}

uint32_t pack(int16_t l, int16_t r) {
  return uint32_t(uint16_t(l)) | uint32_t(uint16_t(r)) << 16;
}

struct Frame {
  float l, r;
};

Frame unpack(uint32_t v) {
  return {int16_t(uint16_t(v)) / 32768.0f, int16_t(uint16_t(v >> 16)) / 32768.0f};
}

// Catmull-Rom interpolation between b and c.
float cubic(float a, float b, float c, float d, float t) {
  return b + 0.5f * t * (c - a + t * (2 * a - 5 * b + 4 * c - d + t * (3 * (b - c) + d - a)));
}

} // namespace

struct TunnelCore {
  // Written by the network thread. Each cell holds one stereo frame.
  std::unique_ptr<std::atomic<uint32_t>[]> ring{new std::atomic<uint32_t>[kCapacity]()};
  std::atomic<int64_t> first{0}, end{0};
  std::atomic<uint32_t> generation{0}, rate{0}, lost{0};
  std::atomic<double> offset{0};     // PC clock minus phone clock
  std::atomic<double> rtt{-1};
  std::atomic<double> streamStart{0}; // PC time of frame position 0
  std::atomic<double> lastAudio{-1};
  std::atomic<float> ages[kAges]{};
  std::atomic<uint32_t> ageCount{0};
  struct Ping {
    double rtt, offset;
  } pings[kPings]{};
  uint32_t pingCount = 0;
  double lastTime = -1;

  // Written by the audio thread.
  std::atomic<double> played{-1};
  std::atomic<double> level{0};
  std::atomic<float> loudest{0};
  std::atomic<uint32_t> underruns{0};
  uint32_t seen = 0;
  bool playing = false;
  double position = 0, ratio = 1;
  double margin = 4, floor = kMinMarginMs; // ms kept in reserve at the lowest point
  double lowest = 1e9, sinceCheck = 0, sinceUnderrun = 0, sinceFloor = 0;
  int fadeIn = 0, fadeOut = 0;
  Frame last{0, 0}, tail{0, 0};

  int receiveAudio(const uint8_t *data, uint32_t size, double now);
  int receivePong(const uint8_t *data, uint32_t size, double now);
  void render(float *left, float *right, uint32_t frames);
  Frame nextTail();
  void startTail() {
    tail = last;
    fadeOut = kFade;
  }
  void silence(float *left, float *right, uint32_t frames);
  void control(double ms, double perMs, int64_t available);

  Frame at(int64_t i) const { return unpack(ring[i & kMask].load(std::memory_order_relaxed)); }
  void put(int64_t i, float l, float r) {
    ring[i & kMask].store(pack(int16_t(l * 32767), int16_t(r * 32767)), std::memory_order_relaxed);
  }
};

int TunnelCore::receiveAudio(const uint8_t *data, uint32_t size, double now) {
  if (size < 28 || (size - 24) % 4 != 0) return 0;
  const uint32_t count = (size - 24) / 4;
  const uint32_t newRate = read<uint32_t>(data + 4);
  const double time = read<double>(data + 8);
  const uint64_t rawPosition = read<uint64_t>(data + 16);
  if (count > kMaxFrames || newRate < 8000 || newRate > 192000 || !std::isfinite(time) ||
      rawPosition > (uint64_t(1) << 52))
    return 0;
  const int64_t start = int64_t(rawPosition);
  const uint8_t *pcm = data + 24;

  int64_t stop = end.load(std::memory_order_relaxed);
  const uint32_t oldRate = rate.load(std::memory_order_relaxed);
  const int64_t limit = newRate / 2;
  bool afterBreak = false;
  if (newRate != oldRate || start > stop + limit || start + limit < stop) {
    // A new stream, or a break too long to bridge: start over.
    stop = start;
    first.store(start, std::memory_order_relaxed);
    end.store(start, std::memory_order_relaxed);
    rate.store(newRate, std::memory_order_relaxed);
    generation.fetch_add(1, std::memory_order_release);
  } else if (start > stop) {
    // Lost packets: fade the last sample out and the next packet in.
    const Frame f = at(stop - 1);
    for (int64_t i = stop; i < start; i++) {
      const float gain = std::max(0.0f, 1 - float(i - stop + 1) / kFade);
      put(i, f.l * gain, f.r * gain);
    }
    lost.fetch_add(uint32_t(start - stop), std::memory_order_relaxed);
    afterBreak = true;
  }
  for (uint32_t i = 0; i < count; i++) {
    int16_t l = read<int16_t>(pcm + i * 4), r = read<int16_t>(pcm + i * 4 + 2);
    if (afterBreak && i < uint32_t(kFade)) {
      l = int16_t(l * int(i + 1) / (kFade + 1));
      r = int16_t(r * int(i + 1) / (kFade + 1));
    }
    ring[(start + i) & kMask].store(pack(l, r), std::memory_order_relaxed);
  }
  end.store(std::max(stop, start + int64_t(count)), std::memory_order_release);

  lastAudio.store(now, std::memory_order_relaxed);
  // All datagrams of one capture share its time, which belongs to the first.
  if (time == lastTime) return 1;
  lastTime = time;
  streamStart.store(time - double(start) * 1000 / newRate, std::memory_order_relaxed);
  if (rtt.load(std::memory_order_relaxed) >= 0) {
    const uint32_t n = ageCount.load(std::memory_order_relaxed);
    // The clock offset is constant enough here; only the spread is used.
    ages[n % kAges].store(float(now + offset.load(std::memory_order_relaxed) - time),
                          std::memory_order_relaxed);
    ageCount.store(n + 1, std::memory_order_release);
  }
  return 1;
}

int TunnelCore::receivePong(const uint8_t *data, uint32_t size, double now) {
  if (size != 24) return 0;
  const double pc = read<double>(data + 8), sent = read<double>(data + 16);
  const double trip = now - sent;
  if (!std::isfinite(pc) || !(trip >= 0 && trip < 5000)) return 0;
  pings[pingCount++ % kPings] = {trip, pc - (sent + now) / 2};
  // The fastest round trip gives the most accurate offset.
  const Ping best = *std::min_element(pings, pings + std::min<uint32_t>(pingCount, kPings),
                                      [](const Ping &a, const Ping &b) { return a.rtt < b.rtt; });
  offset.store(best.offset, std::memory_order_relaxed);
  rtt.store(best.rtt, std::memory_order_relaxed);
  return 2;
}

// Where the sound breaks, its last value fades to zero under whatever follows.
Frame TunnelCore::nextTail() {
  const float gain = fadeOut > 0 ? float(--fadeOut) / kFade : 0;
  return {tail.l * gain, tail.r * gain};
}

void TunnelCore::silence(float *left, float *right, uint32_t frames) {
  for (uint32_t i = 0; i < frames; i++) {
    last = nextTail();
    left[i] = last.l;
    right[i] = last.r;
  }
}

// Steers the buffer so that its lowest point stays at `margin`. The lowest
// point already accounts for packet size and network jitter.
void TunnelCore::control(double ms, double perMs, int64_t available) {
  const double left = (double(available) - position) / perMs;
  lowest = std::min(lowest, left);
  level.store(level.load(std::memory_order_relaxed) * 0.99 + (left + ms / 2) * 0.01,
              std::memory_order_relaxed);
  played.store(position, std::memory_order_relaxed);

  sinceUnderrun += ms;
  sinceFloor += ms;
  if (sinceFloor > 300000) {
    floor = kMinMarginMs; // the network may have improved
    sinceFloor = 0;
  }
  if (sinceUnderrun > 10000 && margin > floor) {
    margin = std::max(floor, margin - 0.5);
    sinceUnderrun = 0;
  }
  sinceCheck += ms;
  if (sinceCheck < 500) return;
  const double excess = lowest - margin;
  if (excess > 60) {
    position += std::floor(excess * perMs); // far behind: skip ahead
    startTail();
    fadeIn = kFade;
    ratio = 1;
  } else {
    ratio = 1 + std::clamp(excess * 0.0005, -0.005, 0.005);
  }
  lowest = 1e9;
  sinceCheck = 0;
}

void TunnelCore::render(float *left, float *right, uint32_t frames) {
  const uint32_t current = generation.load(std::memory_order_acquire);
  const int64_t available = end.load(std::memory_order_acquire);
  const double perMs = rate.load(std::memory_order_relaxed) / 1000.0;
  if (current == 0 || perMs == 0) return silence(left, right, frames);
  if (current != seen) {
    seen = current;
    if (playing) startTail();
    playing = false;
  }
  if (playing && double(available) - position > perMs * 500) {
    startTail(); // output was paused
    playing = false;
  }
  if (!playing) {
    // Enough for one Windows packet (10 ms) and this call on top of the margin.
    const int64_t start = int64_t((margin + 12) * perMs) + frames;
    if (available - first.load(std::memory_order_relaxed) < start) return silence(left, right, frames);
    position = double(available - start);
    playing = true;
    ratio = 1;
    lowest = 1e9;
    sinceCheck = 0;
    fadeIn = kFade;
    level.store(double(start) / perMs, std::memory_order_relaxed);
  }

  uint32_t i = 0;
  for (; i < frames; i++) {
    const int64_t k = int64_t(position);
    if (k + 2 >= available) break;
    const float t = float(position - double(k));
    const Frame a = at(k - 1), b = at(k), c = at(k + 1), d = at(k + 2);
    float gain = 1;
    if (fadeIn > 0) gain = 1 - float(fadeIn--) / (kFade + 1);
    const Frame old = nextTail();
    last = {cubic(a.l, b.l, c.l, d.l, t) * gain + old.l, cubic(a.r, b.r, c.r, d.r, t) * gain + old.r};
    left[i] = last.l;
    right[i] = last.r;
    position += ratio;
  }
  if (i < frames) {
    underruns.fetch_add(1, std::memory_order_relaxed);
    floor = std::min(margin + 1, kMaxMarginMs);
    margin = std::min(margin * 1.5 + 2, kMaxMarginMs);
    sinceUnderrun = sinceFloor = 0;
    startTail();
    playing = false;
    return silence(left + i, right + i, frames - i);
  }
  control(frames / perMs, perMs, available);
}

extern "C" {

TunnelCore *tc_create(void) { return new TunnelCore(); }
void tc_destroy(TunnelCore *core) { delete core; }

static void writeKey(uint64_t key, uint8_t *out) {
  for (int i = 0; i < 8; i++) out[i] = uint8_t(key >> (56 - 8 * i));
}

void tc_make_ping(uint64_t key, double nowMs, uint8_t *out) {
  std::memcpy(out, "ATP1", 4);
  writeKey(key, out + 4);
  std::memcpy(out + 12, &nowMs, 8);
}

void tc_make_bye(uint64_t key, uint8_t *out) {
  std::memcpy(out, "ATB1", 4);
  writeKey(key, out + 4);
}

void tc_make_report_header(uint64_t key, uint8_t *out) {
  std::memcpy(out, "ATS1", 4);
  writeKey(key, out + 4);
}

int tc_receive(TunnelCore *core, const uint8_t *data, uint32_t size, double nowMs) {
  if (size < 4) return 0;
  switch (read<uint32_t>(data)) {
  case 0: return core->receiveAudio(data, size, nowMs);
  case 1: return core->receivePong(data, size, nowMs);
  default: return 0;
  }
}

void tc_render(TunnelCore *core, float *left, float *right, uint32_t frames) {
  core->render(left, right, frames);
  float peak = core->loudest.load(std::memory_order_relaxed);
  for (uint32_t i = 0; i < frames; i++) peak = std::max({peak, std::fabs(left[i]), std::fabs(right[i])});
  core->loudest.store(std::min(peak, 1.0f), std::memory_order_relaxed);
}

float tc_take_level(TunnelCore *core) { return core->loudest.exchange(0, std::memory_order_relaxed); }

uint32_t tc_rate(const TunnelCore *core) { return core->rate.load(std::memory_order_relaxed); }

void tc_stats(const TunnelCore *core, double nowMs, TCStats *out) {
  *out = {};
  out->rttMs = core->rtt.load(std::memory_order_relaxed);
  out->bufferMs = core->level.load(std::memory_order_relaxed);
  out->underruns = core->underruns.load(std::memory_order_relaxed);
  out->lostFrames = core->lost.load(std::memory_order_relaxed);
  const double lastAudio = core->lastAudio.load(std::memory_order_relaxed);
  out->sinceAudioMs = lastAudio < 0 ? -1 : std::max(0.0, nowMs - lastAudio);

  const double played = core->played.load(std::memory_order_relaxed);
  const uint32_t rate = tc_rate(core);
  out->latencyMs = -1;
  if (played >= 0 && out->rttMs >= 0 && rate > 0) {
    const double captured = core->streamStart.load(std::memory_order_relaxed) + played * 1000 / rate;
    out->latencyMs = nowMs + core->offset.load(std::memory_order_relaxed) - captured;
  }

  const uint32_t n = std::min<uint32_t>(core->ageCount.load(std::memory_order_acquire), kAges);
  out->jitterMs = -1;
  if (n >= 50) {
    float ages[kAges];
    for (uint32_t i = 0; i < n; i++) ages[i] = core->ages[i].load(std::memory_order_relaxed);
    std::sort(ages, ages + n);
    out->jitterMs = ages[n * 99 / 100] - ages[0];
  }
}

} // extern "C"
