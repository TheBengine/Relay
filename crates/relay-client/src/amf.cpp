// The optional runtime comes from the display driver, never from the working directory.
#define NOMINMAX
#include <windows.h>
#include <d3d11.h>
#include <wrl/client.h>
#include "gpu_frames.h"
#include <memory>
#include <cstring>
#include "core/Factory.h"
#include "core/Buffer.h"
#include "components/VideoEncoderVCE.h"
#include "components/VideoConverter.h"

using namespace amf;

namespace {
struct Runtime {
    HMODULE dll = LoadLibraryExW(AMF_DLL_NAME, nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    ~Runtime() { if (dll) FreeLibrary(dll); }
};

struct Encoder {
    Runtime runtime; // last to unload
    Microsoft::WRL::ComPtr<ID3D11Device> device;
    AMFFactory* factory = nullptr;
    AMFContextPtr context;
    AMFComponentPtr codec, converter;
    AMFBufferPtr output;
    int width, height, fps, input_width = 0, input_height = 0;
    relay_gpu::Frames frames;
    bool refresh = true;

    ~Encoder() {
        output = nullptr;
        if (converter) converter->Terminate();
        if (codec) codec->Terminate();
        converter = nullptr;
        codec = nullptr;
        if (context) context->Terminate();
    }

    bool init(IDXGIAdapter* adapter, int w, int h, int rate, int bps) {
        width = w; height = h; fps = rate;
        if (!runtime.dll || !adapter || FAILED(D3D11CreateDevice(
            adapter, D3D_DRIVER_TYPE_UNKNOWN, nullptr, 0, nullptr, 0, D3D11_SDK_VERSION,
            &device, nullptr, nullptr))) return false;
        auto init_fn = reinterpret_cast<AMFInit_Fn>(GetProcAddress(runtime.dll, AMF_INIT_FUNCTION_NAME));
        if (!init_fn || init_fn(AMF_FULL_VERSION, &factory) != AMF_OK || !factory ||
            factory->CreateContext(&context) != AMF_OK || context->InitDX11(device.Get()) != AMF_OK ||
            factory->CreateComponent(context, AMFVideoEncoderVCE_AVC, &codec) != AMF_OK) return false;
        if (codec->SetProperty(AMF_VIDEO_ENCODER_USAGE, amf_int64(AMF_VIDEO_ENCODER_USAGE_LOW_LATENCY)) ||
            codec->SetProperty(AMF_VIDEO_ENCODER_FRAMESIZE, AMFConstructSize(w, h)) ||
            codec->SetProperty(AMF_VIDEO_ENCODER_FRAMERATE, AMFConstructRate(rate, 1)) ||
            codec->SetProperty(AMF_VIDEO_ENCODER_PROFILE, amf_int64(AMF_VIDEO_ENCODER_PROFILE_CONSTRAINED_BASELINE)) ||
            codec->SetProperty(AMF_VIDEO_ENCODER_RATE_CONTROL_METHOD, amf_int64(AMF_VIDEO_ENCODER_RATE_CONTROL_METHOD_CBR)) ||
            codec->SetProperty(AMF_VIDEO_ENCODER_TARGET_BITRATE, amf_int64(bps))) return false;
        codec->SetProperty(AMF_VIDEO_ENCODER_ENFORCE_HRD, true);
        codec->SetProperty(AMF_VIDEO_ENCODER_VBV_BUFFER_SIZE, amf_int64(bps / 2));
        codec->SetProperty(AMF_VIDEO_ENCODER_MAX_QP, amf_int64(51));
        codec->SetProperty(AMF_VIDEO_ENCODER_B_PIC_PATTERN, amf_int64(0));
        codec->SetProperty(AMF_VIDEO_ENCODER_LOWLATENCY_MODE, true);
        codec->SetProperty(AMF_VIDEO_ENCODER_IDR_PERIOD, amf_int64(rate * 2));
        if (codec->Init(AMF_SURFACE_NV12, w, h) != AMF_OK) return false;
        // Apply dynamic controls after initialization as well. Some drivers
        // reset these to the usage preset during Init.
        codec->SetProperty(AMF_VIDEO_ENCODER_RATE_CONTROL_SKIP_FRAME_ENABLE, true);
        codec->SetProperty(AMF_VIDEO_ENCODER_IDR_PERIOD, amf_int64(rate * 2));
        return codec->SetProperty(AMF_VIDEO_ENCODER_TARGET_BITRATE, amf_int64(bps)) == AMF_OK;
    }

    bool prepare(int w, int h) {
        if (converter && w == input_width && h == input_height) return true;
        if (converter) { converter->Terminate(); converter = nullptr; }
        input_width = input_height = 0;
        if (factory->CreateComponent(context, AMFVideoConverter, &converter) != AMF_OK ||
            converter->SetProperty(AMF_VIDEO_CONVERTER_MEMORY_TYPE, amf_int64(AMF_MEMORY_DX11)) ||
            converter->SetProperty(AMF_VIDEO_CONVERTER_OUTPUT_FORMAT, amf_int64(AMF_SURFACE_NV12)) ||
            converter->SetProperty(AMF_VIDEO_CONVERTER_OUTPUT_SIZE, AMFConstructSize(width, height)) ||
            converter->Init(AMF_SURFACE_RGBA, w, h) != AMF_OK) return false;
        input_width = w; input_height = h;
        return true;
    }

    int encode(AMFData* data) {
        if (refresh) {
            if (data->SetProperty(AMF_VIDEO_ENCODER_FORCE_PICTURE_TYPE, amf_int64(AMF_VIDEO_ENCODER_PICTURE_TYPE_IDR)) ||
                data->SetProperty(AMF_VIDEO_ENCODER_INSERT_SPS, true) ||
                data->SetProperty(AMF_VIDEO_ENCODER_INSERT_PPS, true)) return -1;
        }
        auto rc = codec->SubmitInput(data);
        if (rc == AMF_INPUT_FULL) return 0; // drop before encoding, retain the IDR request
        if (rc != AMF_OK) return -1;
        refresh = false;
        return 0;
    }

    int convert_ready() {
        if (!converter) return 0;
        AMFDataPtr surface;
        auto rc = converter->QueryOutput(&surface);
        if (rc == AMF_REPEAT) return 0;
        if (rc != AMF_OK) return -1;
        return surface ? encode(surface) : 0;
    }
};
}

extern "C" Encoder* relay_amf_create(IDXGIAdapter* adapter, int w, int h, int fps, int bps) noexcept {
    try {
        auto e = std::make_unique<Encoder>();
        return e->init(adapter,w,h,fps,bps) ? e.release() : nullptr;
    } catch (...) { return nullptr; }
}
extern "C" void relay_amf_destroy(Encoder* e) noexcept { delete e; }
extern "C" void relay_amf_key(Encoder* e) noexcept { e->refresh = true; }
extern "C" int relay_amf_rate(Encoder* e, int bps) noexcept {
    try { return e->codec->SetProperty(AMF_VIDEO_ENCODER_TARGET_BITRATE, amf_int64(bps)); }
    catch (...) { return -1; }
}

// Upload the mapped capture bytes directly into an AMF-owned texture.
// UpdateSubresource snapshots the source before returning. Do not retain the
// caller's memory or write padded/array textures with a shorter source row.
static bool upload_rgba(Encoder* e, const unsigned char* src, int w, int h,
                        AMFSurfacePtr& surface) {
    AMFSurfacePtr gpu;
    if (e->context->AllocSurface(AMF_MEMORY_DX11, AMF_SURFACE_RGBA, w, h, &gpu) != AMF_OK || !gpu)
        return false;
    auto plane = gpu->GetPlaneAt(0);
    if (!plane || !plane->GetNative()) return false;
    auto texture = static_cast<ID3D11Texture2D*>(plane->GetNative());
    D3D11_TEXTURE2D_DESC desc{};
    texture->GetDesc(&desc);
    if (desc.Width != UINT(w) || desc.Height != UINT(h) ||
        desc.Format != DXGI_FORMAT_R8G8B8A8_UNORM || desc.Usage != D3D11_USAGE_DEFAULT ||
        desc.SampleDesc.Count != 1 || desc.ArraySize != 1 || desc.MipLevels != 1) return false;
    Microsoft::WRL::ComPtr<ID3D11DeviceContext> immediate;
    e->device->GetImmediateContext(&immediate);
    if (!immediate) return false;
    {
        AMFContext::AMFDX11Locker lock(e->context);
        immediate->UpdateSubresource(texture, 0, nullptr, src, UINT(w * 4), 0);
    }
    surface = gpu;
    return true;
}

// The input slice is valid only for this call. Copy into an AMF-owned surface.
extern "C" int relay_amf_send(Encoder* e, const unsigned char* src, size_t len,
                              int w, int h, bool rgba, long long pts) noexcept {
    try {
        if (!src || w < 2 || h < 2 || w > 3840 || h > 2160 || (w|h)&1 ||
            len != size_t(w*h)*(rgba ? 8 : 3)/2 || pts < 0 || pts > INT64_MAX/10) return -1;
        if (rgba ? !e->prepare(w,h) : (e->width != w || e->height != h)) return -1;
        AMFSurfacePtr surface;
        const bool uploaded = rgba && upload_rgba(e, src, w, h, surface);
        if (!uploaded) {
            if (e->context->AllocSurface(AMF_MEMORY_HOST, rgba ? AMF_SURFACE_RGBA : AMF_SURFACE_NV12,
                                        w, h, &surface) != AMF_OK) return -1;
            const int stride = rgba ? w*4 : w;
            for (int p=0; p < (rgba ? 1 : 2); ++p) {
                auto plane = surface->GetPlaneAt(p);
                int rows = p ? h/2 : h;
                if (!plane || !plane->GetNative() || plane->GetHPitch() < stride || plane->GetHeight() < rows) return -1;
                auto dst = static_cast<unsigned char*>(plane->GetNative());
                for (int y=0; y<rows; ++y, src+=stride)
                    std::memcpy(dst + size_t(y)*plane->GetHPitch(), src, stride);
            }
        }
        surface->SetPts(pts*10);
        surface->SetDuration(10000000/e->fps);
        if (!rgba) return e->encode(surface);
        if (!uploaded && surface->Convert(AMF_MEMORY_DX11) != AMF_OK) return -1;
        auto rc = e->converter->SubmitInput(surface);
        return (rc == AMF_OK || rc == AMF_INPUT_FULL) ? e->convert_ready() : -1;
    } catch (...) { return -1; }
}

// Output memory is retained until the next poll or destruction.
extern "C" int relay_amf_poll(Encoder* e, const unsigned char** ptr, long long* pts) noexcept {
    try {
        if (e->convert_ready()) return -1;
        AMFDataPtr data;
        auto rc = e->codec->QueryOutput(&data);
        if (rc == AMF_REPEAT) return 0;
        if (rc != AMF_OK) return -1;
        if (!data) return 0;
        e->output = AMFBufferPtr(data);
        if (!e->output || !e->output->GetNative() || !e->output->GetSize() ||
            e->output->GetSize() > 4194304 || data->GetPts() < 0) return -1;
        *ptr = static_cast<const unsigned char*>(e->output->GetNative());
        *pts = data->GetPts()/10;
        return int(e->output->GetSize());
    } catch (...) { return -1; }
}

// The capture pool owns the source. Copy just the active rectangle before
// returning its frame to WGC, including during a window resize.
extern "C" ID3D11Texture2D* relay_share_frame(ID3D11Texture2D* src, ID3D11Texture2D* slot,
                                             UINT w, UINT h) noexcept {
    // Same bound as capture.rs valid_capture_dimensions; the encoder scales it down.
    if (!src || w < 2 || h < 2 || w > 8192 || h > 8192 || UINT64(w)*h > 7680ull*4320) return nullptr;
    D3D11_TEXTURE2D_DESC desc{};
    src->GetDesc(&desc);
    if (desc.Width < w || desc.Height < h || desc.Format != DXGI_FORMAT_B8G8R8A8_UNORM ||
        desc.SampleDesc.Count != 1) return nullptr;
    Microsoft::WRL::ComPtr<ID3D11Device> device;
    src->GetDevice(&device);
    Microsoft::WRL::ComPtr<ID3D11Texture2D> dst = slot;
    if (dst) {
        dst->GetDesc(&desc);
        if (desc.Width != w || desc.Height != h) dst.Reset();
    }
    if (!dst) {
        desc = {};
        desc.Width = w; desc.Height = h;
        desc.Format = DXGI_FORMAT_B8G8R8A8_UNORM;
        desc.ArraySize = desc.MipLevels = desc.SampleDesc.Count = 1;
        desc.BindFlags = D3D11_BIND_SHADER_RESOURCE | D3D11_BIND_RENDER_TARGET;
        desc.MiscFlags = D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX;
        if (FAILED(device->CreateTexture2D(&desc, nullptr, &dst))) return nullptr;
    }
    Microsoft::WRL::ComPtr<ID3D11DeviceContext> ctx;
    device->GetImmediateContext(&ctx);
    relay_gpu::SharedLock lock;
    if (!lock.acquire(dst.Get())) return nullptr;
    D3D11_BOX area{0,0,0,w,h,1};
    ctx->CopySubresourceRegion(dst.Get(), 0, 0, 0, 0, src, 0, &area);
    return lock.release() ? dst.Detach() : nullptr;
}

// 2 requests the existing CPU capture path; no input has reached the codec.
extern "C" int relay_amf_texture(Encoder* e, ID3D11Texture2D* src, long long pts,
                                unsigned char* pixels, size_t bytes, UINT pw, UINT ph) noexcept {
    try {
        if (pts < 0 || pts > INT64_MAX/10) return -1;
        AMFSurfacePtr surface;
        if (e->context->AllocSurface(AMF_MEMORY_DX11, AMF_SURFACE_NV12,
                                    e->width, e->height, &surface) != AMF_OK || !surface) return 2;
        auto plane = surface->GetPlaneAt(0);
        if (!plane) return 2;
        {
            AMFContext::AMFDX11Locker lock(e->context);
            if (!e->frames.transfer(e->device.Get(), src, static_cast<ID3D11Texture2D*>(plane->GetNative()),
                                    e->width, e->height, pixels, bytes, pw, ph)) return 2;
        }
        surface->SetPts(pts*10);
        surface->SetDuration(10000000/e->fps);
        return e->encode(surface);
    } catch (...) { return -1; }
}
