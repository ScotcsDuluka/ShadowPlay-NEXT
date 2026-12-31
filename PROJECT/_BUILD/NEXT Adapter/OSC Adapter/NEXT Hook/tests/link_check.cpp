#include <uih.h>
#include <imgui.h>
#include <cstdio>
#include <cstring>

int main() {
    // Pure link/metadata test: never installs hooks or touches another process.
    const uih::Backend backends[] = {
        uih::Backend::D3D9, uih::Backend::D3D10, uih::Backend::D3D11,
        uih::Backend::D3D12, uih::Backend::Vulkan, uih::Backend::OpenGL
    };
    std::printf("NEXT Hook dependency: %zu-bit / ImGui %s\n",
                 sizeof(void*) * 8, ImGui::GetVersion());
    for (auto backend : backends) {
        const char* name = uih::BackendName(backend);
        if (!name || !*name) return 1;
        std::printf("%s\n", name);
    }
    if (std::strcmp(ImGui::GetVersion(), IMGUI_VERSION) != 0) return 2;
    return 0;
}
