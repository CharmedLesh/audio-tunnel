// Plays the running PC program through the real core, without sound output.
// Usage: live.exe <PC address> <key> [seconds]
#include "../ios/core/TunnelCore.h"

#include <winsock2.h>
#include <ws2tcpip.h>

#include <cmath>
#include <cstdio>
#include <cstdlib>

static double now() {
  LARGE_INTEGER c, f;
  QueryPerformanceCounter(&c);
  QueryPerformanceFrequency(&f);
  return double(c.QuadPart) * 1000 / double(f.QuadPart);
}

int main(int argc, char **argv) {
  if (argc < 3) return 2;
  WSADATA w;
  if (WSAStartup(MAKEWORD(2, 2), &w)) return 1;
  SOCKET s = socket(AF_INET, SOCK_DGRAM, 0);
  sockaddr_in a{};
  a.sin_family = AF_INET;
  a.sin_port = htons(47800);
  inet_pton(AF_INET, argv[1], &a.sin_addr);
  connect(s, reinterpret_cast<sockaddr *>(&a), sizeof a);
  u_long on = 1;
  ioctlsocket(s, FIONBIO, &on);
  const uint64_t key = std::strtoull(argv[2], nullptr, 16);
  const double seconds = argc > 3 ? std::atof(argv[3]) : 10, begin = now();
  TunnelCore *core = tc_create();
  double ping = 0, call = begin;
  int audio = 0, pongs = 0, bad = 0;
  float l[128], r[128], previous = 0, step = 0, peak = 0;
  while (now() - begin < seconds * 1000) {
    if (now() >= ping) {
      uint8_t b[TC_PING_SIZE];
      tc_make_ping(key, now(), b);
      send(s, reinterpret_cast<char *>(b), sizeof b, 0);
      ping = now() + 250;
      // The same report as the iPhone app sends, for a made-up speaker.
      TCStats t;
      tc_stats(core, now(), &t);
      char m[600];
      tc_make_report_header(key, reinterpret_cast<uint8_t *>(m));
      const int size = std::snprintf(m + TC_REPORT_HEADER_SIZE, sizeof m - TC_REPORT_HEADER_SIZE,
          R"({"name":"Test phone","latencyMs":%f,"rttMs":%f,"jitterMs":%f,"bufferMs":%f,"outputMs":88.3,"underruns":%u,"lostMs":0,"output":"Test speaker","outputKind":"bluetooth"})",
          t.latencyMs < 0 ? -1 : t.latencyMs + 88.3, t.rttMs, t.jitterMs, t.bufferMs, t.underruns);
      send(s, m, TC_REPORT_HEADER_SIZE + size, 0);
    }
    char b[2048];
    int n;
    while ((n = recv(s, b, sizeof b, 0)) > 0) {
      const int kind = tc_receive(core, reinterpret_cast<uint8_t *>(b), uint32_t(n), now());
      (kind == 1 ? audio : kind == 2 ? pongs : bad)++;
    }
    while (now() >= call) {
      tc_render(core, l, r, 128);
      for (float v : l) {
        step = std::fmax(step, std::fabs(v - previous));
        peak = std::fmax(peak, std::fabs(v));
        previous = v;
      }
      call += 128 / 48.0;
    }
  }
  TCStats t;
  tc_stats(core, now(), &t);
  std::printf("audio %d pongs %d bad %d rate %u | latency %.1f buffer %.1f jitter %.2f rtt %.2f | underruns %u lost %u | peak %.3f max step %.4f\n",
              audio, pongs, bad, tc_rate(core), t.latencyMs, t.bufferMs, t.jitterMs, t.rttMs, t.underruns, t.lostFrames, peak, step);
  uint8_t bye[TC_BYE_SIZE];
  tc_make_bye(key, bye);
  send(s, reinterpret_cast<char *>(bye), sizeof bye, 0);
  tc_destroy(core);
  return audio > 0 ? 0 : 1;
}
