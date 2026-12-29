#pragma once
// Explicit session-scoped D3D11 producer for the new NEXT Hook path.
// It is not connected to the legacy global mapping and does not discover,
// open, inject into, or capture any other process.
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <d3d11.h>
#include <dxgi1_2.h>
#include <wrl/client.h>
#include <cstdint>
namespace osc::next_frame_publisher {
struct FrameTicket {
    HANDLE readHandle = nullptr; // borrowed until publisher reallocates or resets
    LUID adapter{};
    UINT width = 0, height = 0;
    std::uint64_t generation = 0, sequence = 0;
    bool visible = false;
    wchar_t resourceName[128]{};
};
enum class PublishResult { Copied, Busy, Invalid, DeviceError, RateLimited };
// Single producer, called only on the serialized Host GPU lane.
// An explicitly trusted consumer binds a ticket synchronously before the
// producer can recreate its surface. For a different process the future
// authenticated session broker must transfer the read-only handle and ticket;
// this class never performs process discovery or remote operations.
class Publisher final {
public:
    Publisher() = default;
    ~Publisher() { Reset(); }
    Publisher(const Publisher&) = delete;
    Publisher& operator=(const Publisher&) = delete;
    HRESULT Initialize(ID3D11Device* device);
    // Opt-in authenticated broker uses a session-scoped named resource; default stays anonymous.
    void EnableNamedResource() noexcept { namedResource_=true; }
    PublishResult Publish(ID3D11Texture2D* hostOwnedFrame);
    const char* LastFailure() const noexcept { return lastFailure_; }
    HRESULT LastError() const noexcept { return lastError_; }
    void Hide() noexcept { ticket_.visible = false; }
    void Reset() noexcept;
    FrameTicket Snapshot() const noexcept { return ticket_; }
private:
    HRESULT Reallocate(UINT width, UINT height);
    Microsoft::WRL::ComPtr<ID3D11Device> device_;
    Microsoft::WRL::ComPtr<ID3D11DeviceContext> context_;
    Microsoft::WRL::ComPtr<ID3D11Texture2D> texture_;
    Microsoft::WRL::ComPtr<IDXGIKeyedMutex> mutex_;
    FrameTicket ticket_{};
    std::uint64_t generationCounter_ = 0;
    const char* lastFailure_ = nullptr;
    HRESULT lastError_ = S_OK;
    bool namedResource_ = false;
};

// Process-local, opt-in publication lane for a cooperative owned session.
// The broker/controller must authenticate the consumer and supply a nonzero
// capability. There is no public command-line, network, or global-mapping
// entry point and no automatic activation. Acquired ticket handles are local
// duplicates owned by the caller and valid until explicitly closed.
HRESULT BeginOwnedLane(ID3D11Device*,std::uint64_t capability);
bool OwnedLaneActive() noexcept;
void SetOwnedLaneFpsLimit(int fps);
PublishResult PublishOwnedLaneIfActive(ID3D11Texture2D*,bool visible);
HRESULT AcquireOwnedLaneTicket(std::uint64_t capability,FrameTicket* ticket);
// A consumer acknowledges only after copying the exact generation/sequence.
// The Host never waits; it drops paints while a ticket is outstanding.
HRESULT AcknowledgeOwnedLaneTicket(std::uint64_t capability,std::uint64_t generation,std::uint64_t sequence);
void EndOwnedLane(std::uint64_t capability);
void StopOwnedLaneForHostShutdown();
}