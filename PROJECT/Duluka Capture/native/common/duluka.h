#pragma once
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

enum { DL_ABI = 1, DL_OK = 0, DL_BAD_ARG = 1, DL_BAD_ABI = 2,
       DL_GPU_MISMATCH = 3, DL_UNSUPPORTED = 4, DL_BUSY = 5 };
typedef struct {
    uint32_t abi;
    uint32_t size;
    uint32_t requested_luid[2];
    uint32_t device_luid[2];
    uint32_t max_api;
} dl_request;

int32_t dl_nvenc_version(uint32_t max_api, uint32_t *api);
typedef struct dl_encoder dl_encoder;
int32_t dl_open(uint32_t abi, void *texture, uint64_t luid, dl_encoder **out);
int32_t dl_open_configured(uint32_t abi, void *texture, uint64_t luid, uint32_t fps, uint32_t bitrate_mbps, dl_encoder **out);
int32_t dl_encode(dl_encoder *e, uint64_t pts, uint8_t *dst, uint32_t capacity, uint32_t *length, uint64_t *timestamp);
int32_t dl_close(dl_encoder **slot);
/* Linked only by the mock-nvenc feature. No GPU resources are allocated. */
typedef struct dl_mock dl_mock;
int32_t dl_mock_open(const dl_request *request, dl_mock **out);
int32_t dl_mock_submit(dl_mock *session, uint64_t texture_id);
int32_t dl_mock_drain(dl_mock *session, uint64_t *released_id);
int32_t dl_mock_close(dl_mock **session);
#ifdef __cplusplus
}
#endif
