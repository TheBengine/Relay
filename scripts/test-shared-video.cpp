// SPDX-License-Identifier: AGPL-3.0-or-later
// Opt-in Windows test. Generated textures only. No desktop, microphone or network.
// Build from an x64 Developer Prompt in a scratch directory with cl /std:c++17 /EHsc
// /I<repo>/vendor/amf-1.5.3 /I<repo>/vendor/nv-codec-headers test-shared-video.cpp
// amf.cpp nvenc.cpp d3d11.lib dxgi.lib ole32.lib (use full source paths).
#include <d3d11.h>
#include <wrl/client.h>
#include <vector>
#include <cstdio>
#include <memory>
using Microsoft::WRL::ComPtr;

extern "C" ID3D11Texture2D* relay_share_frame(ID3D11Texture2D*, ID3D11Texture2D*, UINT, UINT);
extern "C" void* relay_amf_create(IDXGIAdapter*, int, int, int, int);
extern "C" void* relay_nv_create(IDXGIAdapter*, int, int, int, int);
extern "C" int relay_amf_texture(void*, ID3D11Texture2D*, long long, unsigned char*, size_t, UINT, UINT);
extern "C" int relay_nv_texture(void*, ID3D11Texture2D*, long long, unsigned char*, size_t, UINT, UINT);
extern "C" int relay_amf_poll(void*, const unsigned char**, long long*);
extern "C" int relay_nv_poll(void*, const unsigned char**, long long*);
extern "C" void relay_amf_destroy(void*);
extern "C" void relay_nv_destroy(void*);

#define CHECK(expr) do { if (!(expr)) { std::fprintf(stderr,"Failed at %d: %s\n",__LINE__,#expr); return 1; } } while (0)

int main(int argc, char** argv) {
    ComPtr<ID3D11Device> device;
    ComPtr<ID3D11DeviceContext> ctx;
    CHECK(SUCCEEDED(D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr,
        D3D11_CREATE_DEVICE_BGRA_SUPPORT, nullptr, 0, D3D11_SDK_VERSION, &device, nullptr, &ctx)));
    ComPtr<IDXGIDevice> dx;
    ComPtr<IDXGIAdapter> adapter;
    DXGI_ADAPTER_DESC gpu{};
    CHECK(SUCCEEDED(device.As(&dx)) && SUCCEEDED(dx->GetAdapter(&adapter)) &&
          SUCCEEDED(adapter->GetDesc(&gpu)));
    const bool amd = gpu.VendorId == 0x1002;
    CHECK(amd || gpu.VendorId == 0x10de);
    auto create = amd ? relay_amf_create : relay_nv_create;
    auto submit = amd ? relay_amf_texture : relay_nv_texture;
    auto poll = amd ? relay_amf_poll : relay_nv_poll;
    std::unique_ptr<void, void(*)(void*)> encoder(create(adapter.Get(),1280,720,60,4000000),
        amd ? relay_amf_destroy : relay_nv_destroy);
    CHECK(encoder);
    D3D11_TEXTURE2D_DESC desc{};
    desc.Width = 1920;
    desc.Height = 1080;
    desc.Format = DXGI_FORMAT_B8G8R8A8_UNORM;
    desc.SampleDesc.Count = desc.MipLevels = desc.ArraySize = 1;
    ComPtr<ID3D11Texture2D> src, shared;
    CHECK(SUCCEEDED(device->CreateTexture2D(&desc, nullptr, &src)));
    CHECK(!relay_share_frame(src.Get(), nullptr, 1921, 1080));
    std::vector<unsigned char> thumb(640*360*4);
    std::unique_ptr<FILE, decltype(&fclose)> output(argc == 2 ? std::fopen(argv[1],"wbx") : nullptr, fclose);
    CHECK(argc == 1 || output);
    for (int i=0; i<120; ++i) {
        const bool red = (i/20)%2 == 0;
        const bool resized = i >= 60;
        const long long pts = (i+1)*1000000LL/60;
        std::vector<unsigned> color(1920*1080, red ? 0xffff0000 : 0xff0000ff);
        ctx->UpdateSubresource(src.Get(), 0, nullptr, color.data(), 1920*4, 0);
        auto p = relay_share_frame(src.Get(), shared.Get(), resized ? 1280 : 1920, resized ? 720 : 1080);
        CHECK(p);
        shared.Reset();
        shared.Attach(p);
        if (!i) CHECK(submit(encoder.get(), p, pts, thumb.data(), 1, 640, 360) == 2);
        CHECK(submit(encoder.get(), p, pts, i%2 ? nullptr : thumb.data(), thumb.size(), 640, 360) == 0);
        if (!(i%2)) {
            CHECK(thumb[red ? 0 : 2] > 230 && thumb[red ? 2 : 0] < 15 && thumb[1] < 15 && thumb[3] == 255);
        }
        const unsigned char* data = nullptr;
        long long timestamp = 0;
        int len = 0;
        for (int j=0; j<500 && !len; ++j) {
            len = poll(encoder.get(), &data, &timestamp);
            if (!len) Sleep(1);
        }
        CHECK(len > 0 && data && timestamp == pts);
        if (output) CHECK(std::fwrite(data, 1, len, output.get()) == size_t(len));
    }
    std::printf("PASS %s, 120 shared frames, resize, preview on/off, colors and timestamps\n",amd ? "AMF" : "NVENC");
}
