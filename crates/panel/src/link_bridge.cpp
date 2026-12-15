// Minimal C ABI for the pinned Ableton Link tempo and phase API.
#include <ableton/Link.hpp>
#include <chrono>
#include <cstdint>
#include <memory>

extern "C" {
struct HpLinkSample {
    double beat;
    double bpm;
    std::uint64_t peers;
};

ableton::Link* hp_link_open(double tempo) noexcept {
    try {
        auto link = std::make_unique<ableton::Link>(tempo);
        link->enable(true);
        return link.release();
    } catch (...) {
        return nullptr;
    }
}

void hp_link_close(ableton::Link* link) noexcept { delete link; }

std::int64_t hp_link_micros(const ableton::Link* link) noexcept {
    return link->clock().micros().count();
}

// Called only by the audio thread. A zero tempo request preserves the session tempo.
HpLinkSample hp_link_sample(ableton::Link* link, std::int64_t micros, double quantum,
                            double tempo, bool start) noexcept {
    auto session = link->captureAudioSessionState();
    const auto time = std::chrono::microseconds(micros);
    if (tempo > 0.) session.setTempo(tempo, time);
    if (start) session.requestBeatAtTime(0., time, quantum);
    if (tempo > 0. || start) link->commitAudioSessionState(session);
    return {session.beatAtTime(time, quantum), session.tempo(), link->numPeers()};
}
}
