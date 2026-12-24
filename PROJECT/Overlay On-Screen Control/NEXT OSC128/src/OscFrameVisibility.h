#pragma once

#include <cstddef>
#include <cstdint>

namespace osc {

// CEF OSR surfaces use BGRA pixels. Alpha zero means the pixel contributes
// nothing to the desktop composition; any non-zero alpha is visible content.
inline bool HasVisibleAlphaBGRA(
    const void* pixels,
    int width,
    int height,
    std::uint8_t alphaThreshold = 0) noexcept {
    if (!pixels || width <= 0 || height <= 0)
        return false;

    const auto* bgra = static_cast<const std::uint8_t*>(pixels);
    const std::size_t count =
        static_cast<std::size_t>(width) * static_cast<std::size_t>(height);

    for (std::size_t pixel = 0; pixel < count; ++pixel) {
        if (bgra[pixel * 4 + 3] > alphaThreshold)
            return true;
    }
    return false;
}

} // namespace osc
