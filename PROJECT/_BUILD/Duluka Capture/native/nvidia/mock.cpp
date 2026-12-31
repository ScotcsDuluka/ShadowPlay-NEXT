#include "duluka.h"
#include <new>
static_assert(sizeof(dl_request) == 28);
struct dl_mock { uint64_t pending; };

extern "C" int32_t dl_mock_open(const dl_request *r, dl_mock **out) {
    if (!out || *out || !r) return DL_BAD_ARG;
    if (r->abi != DL_ABI || r->size != sizeof(dl_request)) return DL_BAD_ABI;
    if (!(r->device_luid[0] | r->device_luid[1])) return DL_BAD_ARG;
    for (int i=0; i<2; ++i)
        if (r->requested_luid[i] != r->device_luid[i]) return DL_GPU_MISMATCH;
    uint32_t api = 0;
    const auto status = dl_nvenc_version(r->max_api, &api);
    if (status != DL_OK) return status;
    *out = new (std::nothrow) dl_mock{};
    return *out ? DL_OK : DL_BUSY;
}
extern "C" int32_t dl_mock_submit(dl_mock *s, uint64_t id) {
    if (!s || !id) return DL_BAD_ARG;
    if (s->pending) return DL_BUSY;
    s->pending = id;
    return DL_OK;
}
extern "C" int32_t dl_mock_drain(dl_mock *s, uint64_t *id) {
    if (!s || !id) return DL_BAD_ARG;
    *id = s->pending;
    s->pending = 0;
    return DL_OK;
}
extern "C" int32_t dl_mock_close(dl_mock **s) {
    if (!s || !*s) return DL_BAD_ARG;
    if ((*s)->pending) return DL_BUSY;
    delete *s;
    *s = nullptr;
    return DL_OK;
}
