#pragma once
#include <cstdint>
#include <limits>

namespace osc {
// Faster checks are only permitted during the short initial reveal. They
// never determine visibility: the actual GPU/CPU alpha result still does.
inline constexpr std::uint64_t kOpeningVisibilityBudgetMs = 250;
inline constexpr unsigned kOpeningVisibilityIntervalMs = 16;
inline constexpr unsigned kSteadyVisibilityProbeMs = 100;
inline constexpr unsigned kSteadyVisibilityReadbackMs = 50;

constexpr std::uint64_t OpeningVisibilityDeadline(std::uint64_t now) noexcept {
    const auto max = std::numeric_limits<std::uint64_t>::max();
    return now > max - kOpeningVisibilityBudgetMs ? max : now + kOpeningVisibilityBudgetMs;
}
constexpr bool OpeningVisibilityPending(std::uint64_t now, std::uint64_t deadline,
                                        bool open, bool hasPositiveAlpha) noexcept {
    return open && !hasPositiveAlpha && deadline != 0 && now < deadline;
}
constexpr unsigned VisibilityProbeInterval(std::uint64_t now, std::uint64_t deadline,
                                          bool open, bool hasPositiveAlpha) noexcept {
    return OpeningVisibilityPending(now, deadline, open, hasPositiveAlpha)
        ? kOpeningVisibilityIntervalMs : kSteadyVisibilityProbeMs;
}
}
