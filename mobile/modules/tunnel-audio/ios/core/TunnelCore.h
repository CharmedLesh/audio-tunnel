// Protocol and jitter buffer shared by the phone apps. Plain C so that Swift
// and JNI can call it.
//
// Threads: one network thread calls tc_receive, one audio thread calls
// tc_render, any thread may call tc_stats and tc_rate. Nothing blocks.
//
// UDP datagrams, little endian:
//   phone -> PC  "ATP1", u64 key (big endian), f64 phone time (ms)    ping, also keeps the stream alive
//                "ATB1", u64 key (big endian)                         goodbye
//                "ATS1", u64 key (big endian), JSON                   what the phone measured, see udp.rs on the PC
//   PC -> phone  u32 0, u32 rate, f64 capture time (ms), u64 frame position, i16 stereo samples
//                (a capture larger than one datagram is split; all parts carry the same time)
//                u32 1, u32 0, f64 PC time (ms), f64 echoed phone time (ms)
#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct TunnelCore TunnelCore;

#define TC_PING_SIZE 20
#define TC_BYE_SIZE 12
#define TC_REPORT_HEADER_SIZE 12

typedef struct {
  double rttMs;       // fastest recent round trip, -1 if unknown
  double jitterMs;    // spread of packet delivery (99 %), -1 if unknown
  double bufferMs;    // average audio waiting to be played
  double latencyMs;   // from capture on the PC to the render call, -1 if unknown
  double sinceAudioMs; // time since the last audio packet, -1 if none yet
  uint32_t underruns;
  uint32_t lostFrames;
} TCStats;

TunnelCore *tc_create(void);
void tc_destroy(TunnelCore *core);

void tc_make_ping(uint64_t key, double nowMs, uint8_t *out);
void tc_make_bye(uint64_t key, uint8_t *out);
/// The JSON follows these bytes.
void tc_make_report_header(uint64_t key, uint8_t *out);

/// Handles one datagram. Returns 1 for audio, 2 for a pong, 0 if it was invalid.
int tc_receive(TunnelCore *core, const uint8_t *data, uint32_t size, double nowMs);

/// Fills both channels; silence when there is nothing to play.
void tc_render(TunnelCore *core, float *left, float *right, uint32_t frames);

/// Highest sample played since the last call, 0 to 1. For a level meter; one caller only.
float tc_take_level(TunnelCore *core);

/// Sample rate of the stream, 0 before the first packet.
uint32_t tc_rate(const TunnelCore *core);
void tc_stats(const TunnelCore *core, double nowMs, TCStats *out);

#ifdef __cplusplus
}
#endif
