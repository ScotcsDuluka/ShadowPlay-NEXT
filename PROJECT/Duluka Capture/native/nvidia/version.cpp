#include "duluka.h"
#ifdef DULUKA_CHECK_SDK
#include <nvEncodeAPI.h>
static_assert(NVENCAPI_MAJOR_VERSION == 13 && NVENCAPI_MINOR_VERSION == 0,
              "Review SDK compatibility before changing the 13.0 baseline");
#endif

// Driver maximum uses major << 4 | minor. Never request newer than our headers.
extern "C" int32_t dl_nvenc_version(uint32_t max_api, uint32_t *api) {
    if (!api) return DL_BAD_ARG;
    *api = 0;
    if (max_api < 0xd0u) return DL_UNSUPPORTED;
    constexpr uint32_t target = 0xd0u;
    *api = (target >> 4) | ((target & 15u) << 24);
    return DL_OK;
}
