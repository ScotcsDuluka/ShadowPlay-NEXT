// Intel AVC for the shared D3D11 surface. The session, time base, audio and
// MP4 writer stay in Rust. Only the hardware D3D11 implementation is accepted.
#define NOMINMAX
#include <d3d11.h>
#include <d3d10.h>
#include <wrl/client.h>
#pragma warning(push)
#pragma warning(disable:4201)
#include <vpl/mfxvideo.h>
#pragma warning(pop)
#include <cstdio>
#include <cstdint>
#include <memory>
#include <cstring>
#include <vector>
using Microsoft::WRL::ComPtr;
#include "qsv_pointer.h"
namespace {
struct Frame {
    mfxFrameSurface1 surface{};
    ComPtr<ID3D11Texture2D> texture;
    ComPtr<ID3D11VideoProcessorOutputView> view;
};
struct Encoder {
    PointerPass pointer;
    ComPtr<ID3D11Texture2D> source;
    // Surfaces are application-owned for the entire session. GetHDL is
    // the only supported operation: no driver-side CPU locks or allocations.
    mfxFrameAllocator allocator{};
    static mfxStatus MFX_CDECL handle(mfxHDL, mfxMemId id, mfxHDL* out) {
        if (!id || !out) return MFX_ERR_NULL_PTR;
        auto pair = reinterpret_cast<mfxHDLPair*>(out);
        pair->first = id;
        pair->second = nullptr; // subresource 0
        return MFX_ERR_NONE;
    }
    static mfxStatus MFX_CDECL alloc(mfxHDL, mfxFrameAllocRequest*, mfxFrameAllocResponse*) {
        return MFX_ERR_UNSUPPORTED;
    }
    static mfxStatus MFX_CDECL lock(mfxHDL, mfxMemId, mfxFrameData*) {
        return MFX_ERR_UNSUPPORTED;
    }
    static mfxStatus MFX_CDECL release(mfxHDL, mfxFrameAllocResponse*) {
        return MFX_ERR_UNSUPPORTED;
    }
    ComPtr<ID3D11DeviceContext> context;
    ComPtr<ID3D11VideoContext> video;
    ComPtr<ID3D11VideoProcessor> processor;
    ComPtr<ID3D11VideoProcessorInputView> input;
    std::vector<Frame> pool;
    mfxSession session{};
    bool active = false;
    uint32_t fps = 0, kbps = 0;
    uint64_t frames = 0, bytes = 0;
    int start(ID3D11Texture2D* texture, uint64_t luid, uint32_t rate, uint32_t mbps) {
        source = texture;
        fps = rate;
        kbps = mbps ? mbps * 1000u : 2000u;
        ComPtr<ID3D11Device> device;
        source->GetDevice(&device);
        device->GetImmediateContext(&context);
        ComPtr<IDXGIDevice> dxgi;
        ComPtr<IDXGIAdapter> adapter;
        DXGI_ADAPTER_DESC desc{};
        if (FAILED(device.As(&dxgi)) || FAILED(dxgi->GetAdapter(&adapter)) ||
            FAILED(adapter->GetDesc(&desc)) || desc.VendorId != 0x8086 ||
            ((uint64_t(desc.AdapterLuid.HighPart) << 32) | desc.AdapterLuid.LowPart) != luid) return 3;
        D3D11_TEXTURE2D_DESC t{};
        source->GetDesc(&t);
        if (t.Format != DXGI_FORMAT_B8G8R8A8_UNORM || (t.Width | t.Height) & 1 ||
            t.Width > 4096 || t.Height > 4096 || t.Width < 128 || t.Height < 128) return 4;
        ComPtr<ID3D10Multithread> mt;
        if (FAILED(context.As(&mt))) return 5;
        mt->SetMultithreadProtected(TRUE);
        if(int code=pointer.init(device.Get(),source.Get())) return code;
        // Legacy hardware entry point keeps support for Intel's 1.x DCH
        // runtime. Link only the Intel dispatcher, never a software codec.
        mfxVersion ver{};
        ver.Major = 1; ver.Minor = 19;
#pragma warning(push)
#pragma warning(disable:4996)
        auto st = MFXInit(MFX_IMPL_HARDWARE_ANY | MFX_IMPL_VIA_D3D11, &ver, &session);
#pragma warning(pop)
        if (st < 0 || !session) return 100 - st;
        mfxIMPL impl{};
        if (MFXQueryIMPL(session, &impl) < 0 ||
            (impl & 0x0f00) != MFX_IMPL_VIA_D3D11) return 201;
        switch (MFX_IMPL_BASETYPE(impl)) {
            case MFX_IMPL_HARDWARE: case MFX_IMPL_HARDWARE2:
            case MFX_IMPL_HARDWARE3: case MFX_IMPL_HARDWARE4: break;
            default: return 202;
        }
        st = MFXVideoCORE_SetHandle(session, MFX_HANDLE_D3D11_DEVICE, device.Get());
        if (st != MFX_ERR_NONE) return 300 - st;
        ComPtr<ID3D11VideoDevice> vd;
        if (FAILED(device.As(&vd)) || FAILED(context.As(&video))) return 401;
        D3D11_VIDEO_PROCESSOR_CONTENT_DESC cd{};
        cd.InputFrameFormat = D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE;
        cd.InputWidth = cd.OutputWidth = t.Width;
        cd.InputHeight = cd.OutputHeight = t.Height;
        cd.InputFrameRate = cd.OutputFrameRate = {fps,1};
        cd.Usage = D3D11_VIDEO_USAGE_PLAYBACK_NORMAL;
        ComPtr<ID3D11VideoProcessorEnumerator> ve;
        if (FAILED(vd->CreateVideoProcessorEnumerator(&cd,&ve)) ||
            FAILED(vd->CreateVideoProcessor(ve.Get(),0,&processor))) return 402;
        D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC in{};
        in.ViewDimension = D3D11_VPIV_DIMENSION_TEXTURE2D;
        if (FAILED(vd->CreateVideoProcessorInputView(source.Get(),ve.Get(),&in,&input))) return 403;
        t.Format = DXGI_FORMAT_NV12;
        t.BindFlags = D3D11_BIND_RENDER_TARGET;
        RECT crop{0,0,LONG(t.Width),LONG(t.Height)};
        video->VideoProcessorSetOutputTargetRect(processor.Get(),TRUE,&crop);
        video->VideoProcessorSetStreamDestRect(processor.Get(),0,TRUE,&crop);
        D3D11_VIDEO_PROCESSOR_COLOR_SPACE rgb{}, yuv{};
        rgb.Nominal_Range = 2; // full RGB
        yuv.YCbCr_Matrix = 1; yuv.Nominal_Range = 1; // limited BT.709
        video->VideoProcessorSetStreamColorSpace(processor.Get(),0,&rgb);
        video->VideoProcessorSetOutputColorSpace(processor.Get(),&yuv);
        video->VideoProcessorSetStreamAutoProcessingMode(processor.Get(),0,FALSE);
        video->VideoProcessorSetStreamFrameFormat(processor.Get(),0,D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE);
        mfxVideoParam par{};
        allocator.pthis = this;
        allocator.GetHDL = handle;
        allocator.Lock = allocator.Unlock = lock;
        allocator.Alloc = alloc;
        allocator.Free = release;
        st = MFXVideoCORE_SetFrameAllocator(session,&allocator);
        if (st != MFX_ERR_NONE) return 450 - st;
        par.IOPattern = MFX_IOPATTERN_IN_VIDEO_MEMORY;
        par.AsyncDepth = depth;
        auto& m = par.mfx;
        m.CodecId = MFX_CODEC_AVC;
        m.CodecProfile = MFX_PROFILE_AVC_HIGH;
        m.TargetUsage = MFX_TARGETUSAGE_BEST_SPEED;
        m.GopPicSize = mfxU16(fps * 2);
        m.GopRefDist = 1; // IP only, no reordering
        m.NumRefFrame = 1;
        m.RateControlMethod = MFX_RATECONTROL_CBR;
        m.BRCParamMultiplier = kbps > 65535 ? 2 : 1;
        m.TargetKbps = m.MaxKbps = mfxU16(kbps / m.BRCParamMultiplier);
        // Keep HRD below the shared packet ceiling even at 120 Mbit/s.
        // The default Intel VBV can exceed 8 MiB and reject every submission.
        m.BufferSizeInKB = mfxU16((kbps + 31) / (32 * m.BRCParamMultiplier));
        m.InitialDelayInKB = mfxU16(m.BufferSizeInKB / 2);
        auto& f = m.FrameInfo;
        f.FourCC = MFX_FOURCC_NV12;
        f.ChromaFormat = MFX_CHROMAFORMAT_YUV420;
        f.PicStruct = MFX_PICSTRUCT_PROGRESSIVE;
        f.FrameRateExtN = fps; f.FrameRateExtD = 1;
        f.CropW = mfxU16(t.Width); f.CropH = mfxU16(t.Height);
        f.Width = mfxU16((t.Width+15)&~15u);
        f.Height = mfxU16((t.Height+15)&~15u);
        mfxExtVideoSignalInfo signal{};
        signal.Header = {MFX_EXTBUFF_VIDEO_SIGNAL_INFO, sizeof(signal)};
        signal.VideoFormat = 5; signal.ColourDescriptionPresent = 1;
        signal.ColourPrimaries = signal.TransferCharacteristics = signal.MatrixCoefficients = 1;
        mfxExtBuffer* ext[] = {&signal.Header};
        par.NumExtParam = 1; par.ExtParam = ext;
        mfxFrameAllocRequest req{};
        st = MFXVideoENCODE_QueryIOSurf(session,&par,&req);
        if (st < 0 || req.NumFrameSuggested > 32) return 500 - st;
        st = MFXVideoENCODE_Init(session,&par);
        if (st < 0 || st == MFX_WRN_PARTIAL_ACCELERATION) return 600 - st;
        active = true;
        mfxVideoParam actual{};
        st = MFXVideoENCODE_GetVideoParam(session,&actual);
        if (st < 0) return 700 - st;
        auto& a = actual.mfx;
        if (a.RateControlMethod != MFX_RATECONTROL_CBR || a.GopRefDist != 1 ||
            uint32_t(a.TargetKbps) * (a.BRCParamMultiplier ? a.BRCParamMultiplier : 1u) != kbps ||
            !a.FrameInfo.FrameRateExtD || a.FrameInfo.FrameRateExtN != fps*a.FrameInfo.FrameRateExtD ||
            a.FrameInfo.CropW != f.CropW || a.FrameInfo.CropH != f.CropH) {
            std::fprintf(stderr, "QSV negotiation rejected: requested CBR %u kbps %u fps %ux%u ref=1; actual rc=%u %u kbps %u/%u fps %ux%u ref=%u\n",
                unsigned(kbps), unsigned(fps), unsigned(f.CropW), unsigned(f.CropH),
                unsigned(a.RateControlMethod), unsigned(a.TargetKbps) * (a.BRCParamMultiplier ? a.BRCParamMultiplier : 1u),
                unsigned(a.FrameInfo.FrameRateExtN), unsigned(a.FrameInfo.FrameRateExtD),
                unsigned(a.FrameInfo.CropW), unsigned(a.FrameInfo.CropH), unsigned(a.GopRefDist));
            return 750;
        }
        pool.resize(req.NumFrameSuggested + 1u);
        for (auto& slot : pool) {
            auto& s = slot.surface;
            s.Info = f;
            t.Width = f.Width; t.Height = f.Height;
            if (FAILED(device->CreateTexture2D(&t,nullptr,&slot.texture))) return 751;
            D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC out{};
            out.ViewDimension = D3D11_VPOV_DIMENSION_TEXTURE2D;
            if (FAILED(vd->CreateVideoProcessorOutputView(slot.texture.Get(),ve.Get(),&out,&slot.view))) return 752;
            s.Data.MemId = slot.texture.Get();
        }
        return 0;
    }
    static constexpr unsigned depth = 4, capacity = 8u*1024u*1024u;
    struct Task {
        std::unique_ptr<uint8_t[]> data{new uint8_t[capacity]};
        mfxBitstream bs{};
        mfxSyncPoint sync{};
    } tasks[depth];
    unsigned head=0, count=0;
    // No B frames. Input timestamps outlive submissions without a sync point.
    uint64_t ptsQueue[64]{};
    uint64_t submitted=0;
    bool flushing=false, eof=false;
    int issue(mfxFrameSurface1* surface) {
        if (count == depth) return 803;
        auto& task=tasks[(head+count)%depth];
        task.bs={};
        task.bs.Data=task.data.get();
        task.bs.MaxLength=capacity;
        for (unsigned i=0;i<100;++i) {
            task.sync=nullptr;
            auto st=MFXVideoENCODE_EncodeFrameAsync(session,nullptr,surface,&task.bs,&task.sync);
            if (st==MFX_WRN_DEVICE_BUSY && !task.sync) { Sleep(1); continue; }
            if (st==MFX_ERR_MORE_DATA && !task.sync) {
                if (!surface) eof=true;
                return 0;
            }
            if (st<0 || !task.sync) return 900-st;
            ++count;
            return 0;
        }
        return 804;
    }
    int receive(const uint8_t** data,uint32_t* len,uint64_t* stamp) {
        if (!count || frames>=submitted) return 1100;
        auto& task=tasks[head];
        auto st=MFXVideoCORE_SyncOperation(session,task.sync,2000);
        if (st!=MFX_ERR_NONE) return 1000-st;
        auto& bs=task.bs;
        const auto pts=ptsQueue[frames%64];
        const uint64_t tag=pts/1000*9+(pts%1000*9+500)/1000;
        auto dst=task.data.get();
        const auto limit=capacity;
        if (bs.TimeStamp != tag || !bs.DataLength || bs.DataOffset > limit ||
            bs.DataLength > limit-bs.DataOffset) return 1101;
        if (bs.DataOffset) memmove(dst,dst+bs.DataOffset,bs.DataLength);
        uint32_t n = bs.DataLength;
        // Match NVENC's strict CBR behavior on static scenes. Some Intel
        // drivers leave the HRD budget unfilled. Use AVC filler_data_rbsp
        // (NAL type 12) and carry any oversized picture into future budgets.
        const uint64_t target = (frames+1)*kbps*125ull/fps;
        if (target >= bytes+n+6 && target-bytes <= limit) {
            uint32_t end = uint32_t(target-bytes);
            const uint8_t prefix[] = {0,0,0,1,12};
            memcpy(dst+n,prefix,sizeof(prefix));
            memset(dst+n+5,0xff,end-n-6);
            dst[end-1] = 0x80;
            n = end;
        }
        ++frames; bytes += n;
        *len = n; *stamp = pts;
        *data=dst;
        head=(head+1)%depth;
        --count;
        return 0;
    }
    int submit(uint64_t pts,bool immediate,const uint8_t** data,uint32_t* len,uint64_t* stamp) {
        if (flushing || submitted-frames>=64) return 805;
        mfxFrameSurface1* s = nullptr;
        ID3D11VideoProcessorOutputView* output = nullptr;
        for (auto& slot : pool) if (!slot.surface.Data.Locked) {
            s = &slot.surface;
            output = slot.view.Get();
            break;
        }
        if (!s) return 801;
        D3D11_VIDEO_PROCESSOR_STREAM stream{};
        stream.Enable = TRUE;
        stream.pInputSurface = input.Get();
        if (FAILED(video->VideoProcessorBlt(processor.Get(),output,0,1,&stream))) return 802;
        const uint64_t tag = pts / 1000 * 9 + (pts % 1000 * 9 + 500) / 1000;
        s->Data.TimeStamp = tag;

        int rc=issue(s);
        if (rc) return rc;
        ptsQueue[submitted++%64]=pts;
        if (count && (immediate || count==depth)) return receive(data,len,stamp);
        return 0;
    }
    int drain(const uint8_t** data,uint32_t* len,uint64_t* stamp) {
        flushing=true;
        if (count) return receive(data,len,stamp);
        if (!eof) {
            int rc=issue(nullptr);
            if (rc) return rc;
            if (count) return receive(data,len,stamp);
        }
        return frames==submitted && eof ? 0 : 1201;
    }
    int close() {
        int result=0;
        if (active) {
            // Abandoned output is a failure. Keep storage alive through MFXClose.
            if (count || submitted!=frames) result=1202;
            if (!result && !eof) {
                const uint8_t* data=nullptr;
                uint32_t len=0; uint64_t stamp=0;
                result=drain(&data,&len,&stamp);
                if (len) result=1202;
            }
            if (MFXVideoENCODE_Close(session) < 0 && !result) result = 1301;
            active = false;
        }
        if (session) {
            if (MFXClose(session) < 0 && !result) result = 1302;
            session = nullptr;
        }
        return result;
    }
    ~Encoder() { close(); }
};
}
extern "C" int dl_qsv_open(void* texture, uint64_t luid, uint32_t fps, uint32_t mbps, void** out) noexcept {
    if (!texture || !out || *out || fps<30 || fps>120 || mbps>120) return 1;
    try {
        auto enc = std::make_unique<Encoder>();
        int rc = enc->start(static_cast<ID3D11Texture2D*>(texture),luid,fps,mbps);
        if (!rc) *out = enc.release();
        return rc;
    } catch (...) { return 2; }
}
extern "C" int dl_qsv_packet(Encoder* enc, uint32_t op, uint64_t pts, const uint8_t** data, uint32_t* len, uint64_t* stamp) noexcept {
    if (!enc || !data || !len || !stamp || !enc->active || op>2) return 1;
    *len=0; *data=nullptr;
    if (op==2) return enc->drain(data,len,stamp);
    return enc->submit(pts,op==0,data,len,stamp);
}
extern "C" int dl_qsv_close(Encoder** ptr) noexcept {
    if (!ptr || !*ptr) return 0;
    std::unique_ptr<Encoder> enc(*ptr);
    *ptr = nullptr;
    return enc->close();
}

extern "C" int dl_qsv_pointer(Encoder* e,unsigned x,unsigned y,unsigned w,unsigned h,unsigned mask,const void* bytes) noexcept {
    if(!e || !e->active || !bytes || e->flushing) return 1406;
    return e->pointer.draw(e->context.Get(),e->source.Get(),x,y,w,h,mask,bytes);
}
