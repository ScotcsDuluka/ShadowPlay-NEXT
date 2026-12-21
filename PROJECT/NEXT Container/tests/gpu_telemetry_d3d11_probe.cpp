#include <windows.h>
#include <d3d11.h>
#include <d3dcompiler.h>
#include <dxgi1_2.h>
#include <wrl/client.h>

#include <chrono>
#include <cstdint>
#include <cwchar>
#include <iostream>
#include <thread>

#pragma comment(lib, "d3d11.lib")
#pragma comment(lib, "d3dcompiler.lib")
#pragma comment(lib, "dxgi.lib")

using Microsoft::WRL::ComPtr;

struct Vertex {
    float x;
    float y;
    float z;
};

int wmain(int argc, wchar_t** argv) {
    if (argc != 2) {
        std::wcerr << L"Usage: probe <high-part>_<low-part>\n";
        return 2;
    }

    wchar_t* separator = nullptr;
    const auto high = static_cast<LONG>(std::wcstoul(argv[1], &separator, 16));
    if (!separator || *separator != L'_') {
        std::wcerr << L"Invalid LUID.\n";
        return 2;
    }
    const auto low = static_cast<DWORD>(std::wcstoul(separator + 1, nullptr, 16));
    const LUID wanted{low, high};

    ComPtr<IDXGIFactory1> factory;
    if (FAILED(CreateDXGIFactory1(IID_PPV_ARGS(&factory)))) {
        std::wcerr << L"DXGI factory creation failed.\n";
        return 3;
    }

    ComPtr<IDXGIAdapter1> adapter;
    for (UINT index = 0;; ++index) {
        ComPtr<IDXGIAdapter1> candidate;
        if (factory->EnumAdapters1(index, &candidate) == DXGI_ERROR_NOT_FOUND) {
            break;
        }
        DXGI_ADAPTER_DESC1 description{};
        if (FAILED(candidate->GetDesc1(&description))) {
            continue;
        }
        if (description.AdapterLuid.HighPart == wanted.HighPart &&
            description.AdapterLuid.LowPart == wanted.LowPart) {
            adapter = candidate;
            break;
        }
    }
    if (!adapter) {
        std::wcerr << L"Requested DXGI adapter was not found.\n";
        return 4;
    }

    ComPtr<ID3D11Device> device;
    ComPtr<ID3D11DeviceContext> context;
    D3D_FEATURE_LEVEL featureLevel{};
    if (FAILED(D3D11CreateDevice(
            adapter.Get(), D3D_DRIVER_TYPE_UNKNOWN, nullptr, 0,
            nullptr, 0, D3D11_SDK_VERSION, &device, &featureLevel, &context))) {
        std::wcerr << L"D3D11 device creation failed.\n";
        return 5;
    }

    constexpr char shader[] =
        "struct V { float3 p : POSITION; };"
        "float4 vs(V v) : SV_POSITION { return float4(v.p, 1); }"
        "float4 ps(float4 p : SV_POSITION) : SV_TARGET {"
        "  float x = p.x * 0.003 + p.y * 0.005;"
        "  [unroll] for (int i = 0; i < 64; ++i) x = sin(x * 1.001 + 0.1);"
        "  return float4(abs(x), 0.4, 0.8, 1);"
        "}";
    ComPtr<ID3DBlob> vertexCode;
    ComPtr<ID3DBlob> pixelCode;
    ComPtr<ID3DBlob> errors;
    if (FAILED(D3DCompile(shader, sizeof(shader) - 1, nullptr, nullptr, nullptr,
                          "vs", "vs_4_0", 0, 0, &vertexCode, &errors)) ||
        FAILED(D3DCompile(shader, sizeof(shader) - 1, nullptr, nullptr, nullptr,
                          "ps", "ps_4_0", 0, 0, &pixelCode, &errors))) {
        std::wcerr << L"Shader compilation failed.\n";
        return 6;
    }

    ComPtr<ID3D11VertexShader> vertexShader;
    ComPtr<ID3D11PixelShader> pixelShader;
    if (FAILED(device->CreateVertexShader(vertexCode->GetBufferPointer(),
                                           vertexCode->GetBufferSize(), nullptr,
                                           &vertexShader)) ||
        FAILED(device->CreatePixelShader(pixelCode->GetBufferPointer(),
                                          pixelCode->GetBufferSize(), nullptr,
                                          &pixelShader))) {
        std::wcerr << L"Shader creation failed.\n";
        return 7;
    }

    const D3D11_INPUT_ELEMENT_DESC element{
        "POSITION", 0, DXGI_FORMAT_R32G32B32_FLOAT, 0, 0,
        D3D11_INPUT_PER_VERTEX_DATA, 0};
    ComPtr<ID3D11InputLayout> layout;
    if (FAILED(device->CreateInputLayout(&element, 1, vertexCode->GetBufferPointer(),
                                          vertexCode->GetBufferSize(), &layout))) {
        std::wcerr << L"Input layout creation failed.\n";
        return 8;
    }

    const Vertex vertices[]{{-1.0f, -1.0f, 0.5f},
                            {-1.0f,  3.0f, 0.5f},
                            { 3.0f, -1.0f, 0.5f}};
    D3D11_BUFFER_DESC bufferDescription{};
    bufferDescription.ByteWidth = sizeof(vertices);
    bufferDescription.Usage = D3D11_USAGE_IMMUTABLE;
    bufferDescription.BindFlags = D3D11_BIND_VERTEX_BUFFER;
    D3D11_SUBRESOURCE_DATA bufferData{};
    bufferData.pSysMem = vertices;
    ComPtr<ID3D11Buffer> vertexBuffer;
    if (FAILED(device->CreateBuffer(&bufferDescription, &bufferData, &vertexBuffer))) {
        std::wcerr << L"Vertex buffer creation failed.\n";
        return 9;
    }

    D3D11_TEXTURE2D_DESC textureDescription{};
    textureDescription.Width = 1024;
    textureDescription.Height = 1024;
    textureDescription.MipLevels = 1;
    textureDescription.ArraySize = 1;
    textureDescription.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    textureDescription.SampleDesc.Count = 1;
    textureDescription.Usage = D3D11_USAGE_DEFAULT;
    textureDescription.BindFlags = D3D11_BIND_RENDER_TARGET;
    ComPtr<ID3D11Texture2D> renderTarget;
    if (FAILED(device->CreateTexture2D(&textureDescription, nullptr, &renderTarget))) {
        std::wcerr << L"Render target creation failed.\n";
        return 10;
    }
    ComPtr<ID3D11RenderTargetView> renderTargetView;
    if (FAILED(device->CreateRenderTargetView(renderTarget.Get(), nullptr,
                                               &renderTargetView))) {
        std::wcerr << L"Render target view creation failed.\n";
        return 11;
    }

    D3D11_VIEWPORT viewport{};
    viewport.Width = 1024.0f;
    viewport.Height = 1024.0f;
    viewport.MaxDepth = 1.0f;
    context->OMSetRenderTargets(1, renderTargetView.GetAddressOf(), nullptr);
    context->RSSetViewports(1, &viewport);
    context->IASetInputLayout(layout.Get());
    context->IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    const UINT stride = sizeof(Vertex);
    const UINT offset = 0;
    context->IASetVertexBuffers(0, 1, vertexBuffer.GetAddressOf(), &stride, &offset);
    context->VSSetShader(vertexShader.Get(), nullptr, 0);
    context->PSSetShader(pixelShader.Get(), nullptr, 0);

    std::wcout << L"READY pid=" << GetCurrentProcessId()
               << L" luid=0x" << std::hex << static_cast<DWORD>(wanted.HighPart)
               << L"_0x" << wanted.LowPart << std::endl;
    const auto deadline = std::chrono::steady_clock::now() + std::chrono::seconds(8);
    const float color[] = {0.05f, 0.1f, 0.15f, 1.0f};
    while (std::chrono::steady_clock::now() < deadline) {
        context->ClearRenderTargetView(renderTargetView.Get(), color);
        for (int draw = 0; draw < 64; ++draw) {
            context->Draw(3, 0);
        }
        context->Flush();
        std::this_thread::sleep_for(std::chrono::milliseconds(20));
    }
    context->ClearState();
    return 0;
}
