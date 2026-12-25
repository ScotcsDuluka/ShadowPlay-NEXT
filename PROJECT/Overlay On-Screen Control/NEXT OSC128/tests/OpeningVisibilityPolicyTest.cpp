#include "../src/Rendering/OscOpeningVisibilityPolicy.h"
#include <cassert>
#include <cstdint>
#include <iostream>
#include <limits>

int main() {
    using namespace osc;
    const auto begin = std::uint64_t{1000};
    const auto deadline = OpeningVisibilityDeadline(begin);
    assert(deadline == 1250);
    assert(OpeningVisibilityPending(begin, deadline, true, false));
    assert(VisibilityProbeInterval(begin, deadline, true, false) == 16);
    assert(VisibilityProbeInterval(deadline-1, deadline, true, false) == 16);
    assert(!OpeningVisibilityPending(deadline, deadline, true, false));
    assert(VisibilityProbeInterval(deadline, deadline, true, false) == 100);
    assert(VisibilityProbeInterval(begin, deadline, true, true) == 100);
    assert(VisibilityProbeInterval(begin, deadline, false, false) == 100);
    assert(VisibilityProbeInterval(begin, 0, true, false) == 100);
    // New open obtains a new short deadline; a closed/stale request stays normal.
    const auto next = OpeningVisibilityDeadline(1500);
    assert(VisibilityProbeInterval(1500, next, true, false) == 16);
    assert(VisibilityProbeInterval(1500, deadline, true, false) == 100);
    const auto max = std::numeric_limits<std::uint64_t>::max();
    assert(OpeningVisibilityDeadline(max-10) == max);
    assert(kSteadyVisibilityReadbackMs == 50);
    std::cout << "OpeningVisibilityPolicyTest: all assertions passed\n";
}
