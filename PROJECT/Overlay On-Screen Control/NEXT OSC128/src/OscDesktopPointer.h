#pragma once
#include <array>
#include <cstddef>
namespace osc {
enum class MouseButton : unsigned { Left, Right, Middle };
class DesktopPointer {
public:
    bool held(MouseButton button) const { return clicks_[static_cast<unsigned>(button)] != 0; }
    bool any() const { return clicks_[0] || clicks_[1] || clicks_[2]; }
    void press(MouseButton button, int clicks) { clicks_[static_cast<unsigned>(button)] = clicks; }
    int release(MouseButton button) {
        auto& slot = clicks_[static_cast<unsigned>(button)];
        const int clicks = slot;
        slot = 0;
        return clicks;
    }
    std::array<int, 3> releaseAll() {
        const auto released = clicks_;
        clicks_.fill(0);
        return released;
    }
private:
    std::array<int, 3> clicks_{};
};
}