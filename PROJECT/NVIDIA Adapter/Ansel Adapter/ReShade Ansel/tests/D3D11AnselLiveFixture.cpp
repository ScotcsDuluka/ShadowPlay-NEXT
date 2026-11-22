// Test-owned D3D11 swapchain -> genuine ReShade64 proxy -> real Ansel add-on.
// Never touches a game process, capture device, user desktop frames, or microphone.
#include <windows.h>
#include <d3d11.h>
#include <dxgi.h>
#include <iostream>
#include <string>
#include <cwchar>
#include <cstdint>

static LRESULT CALLBACK FixtureProc(HWND hwnd, UINT message, WPARAM wp, LPARAM lp) {
    if (message == WM_DESTROY) { PostQuitMessage(0); return 0; }
    return DefWindowProcW(hwnd, message, wp, lp);
}
using CreateDeviceSwap = decltype(&D3D11CreateDeviceAndSwapChain);
using RegisterAnsel = BOOL (WINAPI *)(HMODULE);
int wmain(int argc, wchar_t **argv) {
    if (argc < 3 || argc > 4 || wcscmp(argv[1], L"system") != 0) {
        std::cerr << "Usage: D3D11 Ansel Live Fixture.exe system <NVIDIA Ansel Adapter.dll|none> [frames]\n";
        std::cerr << "The genuine ReShade proxy must be alongside this fixture as dxgi.dll.\n";
        return 2;
    }
    const int frames = (argc == 4) ? _wtoi(argv[3]) : 1200;
    if (frames < 5 || frames > 6000) return 2;
    WNDCLASSW cls{};
    cls.hInstance = GetModuleHandleW(nullptr);
    cls.lpfnWndProc = &FixtureProc;
    cls.lpszClassName = L"SPN.TestOwned.D3D11Ansel";
    if (!RegisterClassW(&cls)) { std::cerr << "RegisterClass error=" << GetLastError() << "\n"; return 3; }
    HWND window = CreateWindowW(cls.lpszClassName, L"SPN Ansel D3D11 fixture (test-owned)",
        WS_OVERLAPPEDWINDOW, 100, 100, 720, 560, nullptr, nullptr, cls.hInstance, nullptr);
    if (!window) { std::cerr << "CreateWindow error=" << GetLastError() << "\n"; return 4; }
    ShowWindow(window, SW_SHOW);
    UpdateWindow(window);

    // IMPORTANT: Do not call ReShade's D3D11CreateDeviceAndSwapChain export
    // directly: that path crashed before Ansel could register. Load the genuine
    // Windows D3D11 module; the side-by-side dxgi.dll ReShade proxy intercepts
    // DXGI/D3D11 normally through its registered hooks.
    HMODULE systemD3D11 = LoadLibraryW(L"C:\\Windows\\System32\\d3d11.dll");
    if (!systemD3D11) { std::cerr << "Load system D3D11 failed win32=" << GetLastError() << "\n"; return 5; }
    auto create = reinterpret_cast<CreateDeviceSwap>(GetProcAddress(systemD3D11, "D3D11CreateDeviceAndSwapChain"));
    if (!create) { std::cerr << "System D3D11 export unavailable\n"; return 6; }

    DXGI_SWAP_CHAIN_DESC desc{};
    desc.BufferDesc.Width = 640;
    desc.BufferDesc.Height = 480;
    desc.BufferDesc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    desc.SampleDesc.Count = 1;
    desc.BufferCount = 2;
    desc.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
    desc.OutputWindow = window;
    desc.Windowed = TRUE;
    desc.SwapEffect = DXGI_SWAP_EFFECT_DISCARD;
    ID3D11Device *dev = nullptr;
    ID3D11DeviceContext *ctx = nullptr;
    IDXGISwapChain *swap = nullptr;
    D3D_FEATURE_LEVEL feature{};
    HRESULT hr = create(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr,
        D3D11_CREATE_DEVICE_BGRA_SUPPORT, nullptr, 0, D3D11_SDK_VERSION,
        &desc, &swap, &dev, &feature, &ctx);
    if (FAILED(hr)) hr = create(nullptr, D3D_DRIVER_TYPE_WARP, nullptr,
        D3D11_CREATE_DEVICE_BGRA_SUPPORT, nullptr, 0, D3D11_SDK_VERSION,
        &desc, &swap, &dev, &feature, &ctx);
    if (FAILED(hr) || !swap || !ctx || !dev) {
        std::cerr << "ReShade D3D11CreateDeviceAndSwapChain error=0x" << std::hex
                  << static_cast<unsigned>(hr) << std::dec << "\n";
        return 7;
    }
    std::cout << "D3D11_PROXY_DEVICE_OK pid=" << GetCurrentProcessId()
              << " feature=" << std::hex << static_cast<unsigned>(feature) << std::dec << std::endl;

    if (wcscmp(argv[2], L"none") != 0) {
        HMODULE ansel = LoadLibraryW(argv[2]);
        if (!ansel) { std::cerr << "Ansel LoadLibrary failed win32=" << GetLastError() << "\n"; return 8; }
        auto begin = reinterpret_cast<RegisterAnsel>(GetProcAddress(ansel, "StartNVIDIAAnselAdapter"));
        if (!begin) { std::cerr << "Missing Ansel registration export\n"; return 9; }
        const BOOL registered = begin(ansel);
        std::cout << "ANSEL_REGISTER_RESULT=" << (registered ? 1 : 0) << std::endl;
        if (!registered) return 10;
    } else {
        std::cout << "ANSEL_SKIPPED_FOR_BASELINE" << std::endl;
    }
    int presented = 0;
    for (int i=0; i < frames; ++i) {
        MSG msg{};
        while (PeekMessageW(&msg, nullptr, 0, 0, PM_REMOVE)) {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if (!IsWindow(window)) return 11;
        ID3D11Texture2D *backBuffer = nullptr;
        if (SUCCEEDED(swap->GetBuffer(0, __uuidof(ID3D11Texture2D), reinterpret_cast<void **>(&backBuffer)))) {
            ID3D11RenderTargetView *view = nullptr;
            if (SUCCEEDED(dev->CreateRenderTargetView(backBuffer, nullptr, &view))) {
                const float color[4] = {0.08f,0.14f,0.23f,1.0f};
                ctx->ClearRenderTargetView(view, color);
                view->Release();
            }
            backBuffer->Release();
        }
        hr = swap->Present(0, 0);
        if (FAILED(hr)) {
            std::cerr << "Present failed at i=" << i << " hr=0x" << std::hex
                      << static_cast<unsigned>(hr) << std::dec << "\n";
            return 12;
        }
        presented++;
        if (i == 15) std::cout << "FIRST_PRESENT_BATCH=16" << std::endl;
        Sleep(16);
    }
    std::cout << "FINISHED_D3D11_PRESENTS=" << presented << std::endl;
    ctx->ClearState();
    ctx->Flush();
    swap->Release();
    ctx->Release();
    dev->Release();
    DestroyWindow(window);
    UnregisterClassW(cls.lpszClassName,cls.hInstance);
    // ReShade and Ansel are intentionally lifetime-pinned; process exit reclaims them.
    return 0;
}
