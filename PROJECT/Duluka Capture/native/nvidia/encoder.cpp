#include "duluka.h"
#include <d3d11.h>
#include <wrl/client.h>
#include <nvEncodeAPI.h>
#include <new>
#include <cstring>

using Microsoft::WRL::ComPtr;
// Synchronous, zero reorder, one persistent registered BGRA surface.
// Only the driver entry points are loaded dynamically, from System32.
struct dl_encoder {
    HMODULE dll{};
    NV_ENCODE_API_FUNCTION_LIST fn{};
    void *session{};
    NV_ENC_REGISTERED_PTR registered{};
    NV_ENC_INPUT_PTR mapped{};
    NV_ENC_OUTPUT_PTR bits{};
    bool initialized{}, locked{}, failed{};
    uint32_t w{}, h{}, index{};
    ComPtr<ID3D11Device> device;
    ComPtr<ID3D11Texture2D> texture;

    int init(ID3D11Texture2D *input, uint64_t luid, uint32_t fps, uint32_t bitrate_mbps) {
        texture = input;
        texture->GetDevice(&device);
        ComPtr<IDXGIDevice> dx;
        ComPtr<IDXGIAdapter> adapter;
        DXGI_ADAPTER_DESC desc{};
        if (FAILED(device.As(&dx)) || FAILED(dx->GetAdapter(&adapter)) ||
            FAILED(adapter->GetDesc(&desc)) || desc.VendorId != 0x10de ||
            std::memcmp(&desc.AdapterLuid,&luid,sizeof(luid))) return DL_GPU_MISMATCH;
        D3D11_TEXTURE2D_DESC t{};
        texture->GetDesc(&t);
        w=t.Width; h=t.Height;
        if (t.Format!=DXGI_FORMAT_B8G8R8A8_UNORM || t.SampleDesc.Count!=1 ||
            t.ArraySize!=1 || t.MipLevels!=1 || (w|h)&1u) return DL_BAD_ARG;
        dll=LoadLibraryExW(L"nvEncodeAPI64.dll",nullptr,LOAD_LIBRARY_SEARCH_SYSTEM32);
        if (!dll) return DL_UNSUPPORTED;
        auto version=reinterpret_cast<decltype(&NvEncodeAPIGetMaxSupportedVersion)>(
            GetProcAddress(dll,"NvEncodeAPIGetMaxSupportedVersion"));
        auto create=reinterpret_cast<decltype(&NvEncodeAPICreateInstance)>(
            GetProcAddress(dll,"NvEncodeAPICreateInstance"));
        uint32_t max_api=0,api=0;
        if (!version || !create || version(&max_api) || dl_nvenc_version(max_api,&api)) return DL_UNSUPPORTED;
        fn.version=NV_ENCODE_API_FUNCTION_LIST_VER;
        if (auto rc=create(&fn)) return 100+rc;
        NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS open{};
        open.version=NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS_VER;
        open.deviceType=NV_ENC_DEVICE_TYPE_DIRECTX;
        open.device=device.Get(); open.apiVersion=api;
        if (auto rc=fn.nvEncOpenEncodeSessionEx(&open,&session)) return 200+rc;
        NV_ENC_PRESET_CONFIG preset{};
        preset.version=NV_ENC_PRESET_CONFIG_VER;
        preset.presetCfg.version=NV_ENC_CONFIG_VER;
        const auto tuning=NV_ENC_TUNING_INFO_LOW_LATENCY;
        if (auto rc=fn.nvEncGetEncodePresetConfigEx(session,NV_ENC_CODEC_H264_GUID,
            NV_ENC_PRESET_P3_GUID,tuning,&preset)) return 300+rc;
        auto &cfg=preset.presetCfg;
        cfg.frameIntervalP=1; cfg.gopLength=fps*2;
        if (bitrate_mbps) {
            const uint32_t bps=bitrate_mbps*1000000u;
                // The manual recording slider requests a constant stream rate, including
            // static desktops. Use the encoder's H.264 filler NALs, not file padding.
            cfg.rcParams.rateControlMode=NV_ENC_PARAMS_RC_CBR;
            cfg.encodeCodecConfig.h264Config.enableFillerDataInsertion=1;
            cfg.rcParams.averageBitRate=bps; cfg.rcParams.maxBitRate=bps;
            // Start with a full VBV so low-motion, short recordings do not
            // spend their first seconds filling the driver default reservoir.
            cfg.rcParams.vbvBufferSize=bps/4;
            cfg.rcParams.vbvInitialDelay=cfg.rcParams.vbvBufferSize;
        }
        cfg.rcParams.enableLookahead=0; cfg.rcParams.lookaheadDepth=0;
        cfg.rcParams.zeroReorderDelay=1;
        cfg.encodeCodecConfig.h264Config.repeatSPSPPS=1;
        cfg.encodeCodecConfig.h264Config.idrPeriod=fps*2;
        NV_ENC_INITIALIZE_PARAMS p{};
        p.version=NV_ENC_INITIALIZE_PARAMS_VER;
        p.encodeGUID=NV_ENC_CODEC_H264_GUID; p.presetGUID=NV_ENC_PRESET_P3_GUID;
        p.tuningInfo=tuning; p.encodeConfig=&cfg;
        p.encodeWidth=p.darWidth=w; p.encodeHeight=p.darHeight=h;
        p.frameRateNum=fps; p.frameRateDen=1; p.enablePTD=1;
        if (auto rc=fn.nvEncInitializeEncoder(session,&p)) return 400+rc;
        initialized=true;
        NV_ENC_REGISTER_RESOURCE reg{};
        reg.version=NV_ENC_REGISTER_RESOURCE_VER;
        reg.resourceType=NV_ENC_INPUT_RESOURCE_TYPE_DIRECTX;
        reg.resourceToRegister=texture.Get(); reg.width=w; reg.height=h;
        reg.bufferFormat=NV_ENC_BUFFER_FORMAT_ARGB;
        if (auto rc=fn.nvEncRegisterResource(session,&reg)) return 500+rc;
        registered=reg.registeredResource;
        NV_ENC_CREATE_BITSTREAM_BUFFER b{};
        b.version=NV_ENC_CREATE_BITSTREAM_BUFFER_VER;
        if (auto rc=fn.nvEncCreateBitstreamBuffer(session,&b)) return 600+rc;
        bits=b.bitstreamBuffer;
        return DL_OK;
    }
    int submit(uint64_t pts,uint8_t *dst,uint32_t cap,uint32_t *len,uint64_t *stamp) {
        NV_ENC_MAP_INPUT_RESOURCE m{};
        m.version=NV_ENC_MAP_INPUT_RESOURCE_VER;
        m.registeredResource=registered;
        if (auto rc=fn.nvEncMapInputResource(session,&m)) return 700+rc;
        mapped=m.mappedResource;
        NV_ENC_PIC_PARAMS pic{};
        pic.version=NV_ENC_PIC_PARAMS_VER;
        pic.inputBuffer=mapped; pic.bufferFmt=m.mappedBufferFmt;
        pic.inputWidth=w; pic.inputHeight=h; pic.outputBitstream=bits;
        pic.pictureStruct=NV_ENC_PIC_STRUCT_FRAME;
        pic.inputTimeStamp=pts; pic.frameIdx=index++;
        if (auto rc=fn.nvEncEncodePicture(session,&pic)) return 800+rc;
        NV_ENC_LOCK_BITSTREAM lock{};
        lock.version=NV_ENC_LOCK_BITSTREAM_VER; lock.outputBitstream=bits;
        if (auto rc=fn.nvEncLockBitstream(session,&lock)) return 900+rc;
        locked=true;
        if (!lock.bitstreamBufferPtr || !lock.bitstreamSizeInBytes || lock.bitstreamSizeInBytes>cap) return 1000;
        std::memcpy(dst,lock.bitstreamBufferPtr,lock.bitstreamSizeInBytes);
        if (auto rc=fn.nvEncUnlockBitstream(session,bits)) return 1100+rc;
        locked=false;
        if (auto rc=fn.nvEncUnmapInputResource(session,mapped)) return 1200+rc;
        mapped=nullptr;
        *len=lock.bitstreamSizeInBytes; *stamp=lock.outputTimeStamp;
        return DL_OK;
    }
    int close() {
        int rc=0;
        if (initialized) {
            NV_ENC_PIC_PARAMS eos{};
            eos.version=NV_ENC_PIC_PARAMS_VER; eos.encodePicFlags=NV_ENC_PIC_FLAG_EOS;
            rc|=fn.nvEncEncodePicture(session,&eos);
        }
        if (locked) rc|=fn.nvEncUnlockBitstream(session,bits);
        if (mapped) rc|=fn.nvEncUnmapInputResource(session,mapped);
        if (bits) rc|=fn.nvEncDestroyBitstreamBuffer(session,bits);
        if (registered) rc|=fn.nvEncUnregisterResource(session,registered);
        if (session) rc|=fn.nvEncDestroyEncoder(session);
        if (dll) FreeLibrary(dll);
        return rc ? 1300+rc : 0;
    }
};

extern "C" int32_t dl_open(uint32_t abi,void *texture,uint64_t luid,dl_encoder **out) {
    return dl_open_configured(abi,texture,luid,30,0,out);
}
extern "C" int32_t dl_open_configured(uint32_t abi,void *texture,uint64_t luid,uint32_t fps,uint32_t bitrate_mbps,dl_encoder **out) {
    if (abi!=DL_ABI) return DL_BAD_ABI;
    if (fps<30 || fps>120 || bitrate_mbps>120) return DL_BAD_ARG;
    if (!texture || !out || *out) return DL_BAD_ARG;
    auto e=new(std::nothrow) dl_encoder{};
    if (!e) return DL_BUSY;
    int rc=e->init(static_cast<ID3D11Texture2D*>(texture),luid,fps,bitrate_mbps);
    if (rc) {e->close();delete e;} else *out=e;
    return rc;
}
extern "C" int32_t dl_encode(dl_encoder *e,uint64_t pts,uint8_t *dst,uint32_t cap,uint32_t *len,uint64_t *stamp){
    if (!e || e->failed || !dst || !len || !stamp) return DL_BAD_ARG;
    *len=0;
    int rc=e->submit(pts,dst,cap,len,stamp);
    e->failed=rc!=0;
    return rc;
}
extern "C" int32_t dl_close(dl_encoder **slot){
    if (!slot || !*slot) return DL_BAD_ARG;
    int rc=(*slot)->close(); delete *slot; *slot=nullptr; return rc;
}
