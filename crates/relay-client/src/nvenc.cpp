// Windows x64, D3D11 + NVENC. All calls belong to the RTC owner thread.
// Each in-flight slot owns its texture until its completion event signals.
#define NOMINMAX
#include <windows.h>
#include <d3d11.h>
#include <wrl/client.h>
#include "gpu_frames.h"
#include <array>
#include <cstring>
#include <memory>
#include <vector>
#include "nvEncodeAPI.h"

using Microsoft::WRL::ComPtr;
namespace {
struct Slot {
    ComPtr<ID3D11Texture2D> texture;
    NV_ENC_REGISTERED_PTR registered = nullptr;
    NV_ENC_INPUT_PTR mapped = nullptr;
    NV_ENC_OUTPUT_PTR output = nullptr;
    HANDLE event = nullptr;
    bool subscribed = false;
};

struct Session {
    HMODULE dll = LoadLibraryExW(L"nvEncodeAPI64.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    NV_ENCODE_API_FUNCTION_LIST api{};
    NV_ENC_INITIALIZE_PARAMS init{};
    NV_ENC_CONFIG config{};
    ComPtr<ID3D11Device> device;
    ComPtr<ID3D11DeviceContext> context;
    ComPtr<ID3D11Texture2D> staging;
    void* enc = nullptr;
    std::array<Slot, 4> slots{};
    unsigned head = 0, pending = 0;
    relay_gpu::Frames frames;
    bool refresh = true;
    std::vector<unsigned char> bytes;

    ~Session() {
        if (enc) {
            if (pending) {
                NV_ENC_PIC_PARAMS eos{};
                eos.version = NV_ENC_PIC_PARAMS_VER;
                eos.encodePicFlags = NV_ENC_PIC_FLAG_EOS;
                api.nvEncEncodePicture(enc, &eos);
            }
            for (auto& s : slots) {
                if (s.mapped) {
                    WaitForSingleObject(s.event, 50);
                    api.nvEncUnmapInputResource(enc, s.mapped);
                }
                if (s.registered) api.nvEncUnregisterResource(enc, s.registered);
                if (s.output) api.nvEncDestroyBitstreamBuffer(enc, s.output);
                if (s.subscribed) {
                    NV_ENC_EVENT_PARAMS ev{};
                    ev.version = NV_ENC_EVENT_PARAMS_VER;
                    ev.completionEvent = s.event;
                    api.nvEncUnregisterAsyncEvent(enc, &ev);
                }
            }
            api.nvEncDestroyEncoder(enc);
        }
        for (auto& s : slots) if (s.event) CloseHandle(s.event);
        if (dll) FreeLibrary(dll);
    }

    bool create_slot(Slot& s) {
        D3D11_TEXTURE2D_DESC desc{};
        desc.Width = init.encodeWidth;
        desc.Height = init.encodeHeight;
        desc.MipLevels = desc.ArraySize = desc.SampleDesc.Count = 1;
        desc.Format = DXGI_FORMAT_NV12;
        desc.Usage = D3D11_USAGE_DEFAULT;
        if (FAILED(device->CreateTexture2D(&desc, nullptr, &s.texture))) return false;
        NV_ENC_REGISTER_RESOURCE reg{};
        reg.version = NV_ENC_REGISTER_RESOURCE_VER;
        reg.resourceType = NV_ENC_INPUT_RESOURCE_TYPE_DIRECTX;
        reg.resourceToRegister = s.texture.Get();
        reg.width = desc.Width;
        reg.height = desc.Height;
        reg.bufferFormat = NV_ENC_BUFFER_FORMAT_NV12;
        reg.bufferUsage = NV_ENC_INPUT_IMAGE;
        if (api.nvEncRegisterResource(enc, &reg)) return false;
        s.registered = reg.registeredResource;
        NV_ENC_CREATE_BITSTREAM_BUFFER buffer{};
        buffer.version = NV_ENC_CREATE_BITSTREAM_BUFFER_VER;
        if (api.nvEncCreateBitstreamBuffer(enc, &buffer)) return false;
        s.output = buffer.bitstreamBuffer;
        s.event = CreateEventW(nullptr, FALSE, FALSE, nullptr);
        if (!s.event) return false;
        NV_ENC_EVENT_PARAMS ev{};
        ev.version = NV_ENC_EVENT_PARAMS_VER;
        ev.completionEvent = s.event;
        s.subscribed = api.nvEncRegisterAsyncEvent(enc, &ev) == NV_ENC_SUCCESS;
        return s.subscribed;
    }

    bool open(IDXGIAdapter* adapter, unsigned w, unsigned h, unsigned fps, unsigned bps) {
        if (!dll || !adapter) return false;
        auto create = reinterpret_cast<decltype(&NvEncodeAPICreateInstance)>(
            GetProcAddress(dll, "NvEncodeAPICreateInstance"));
        api.version = NV_ENCODE_API_FUNCTION_LIST_VER;
        if (!create || create(&api) != NV_ENC_SUCCESS) return false;
        if (FAILED(D3D11CreateDevice(adapter, D3D_DRIVER_TYPE_UNKNOWN, nullptr, 0,
            nullptr, 0, D3D11_SDK_VERSION, &device, nullptr, &context))) return false;
        NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS open{};
        open.version = NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS_VER;
        open.apiVersion = NVENCAPI_VERSION;
        open.deviceType = NV_ENC_DEVICE_TYPE_DIRECTX;
        open.device = device.Get();
        if (api.nvEncOpenEncodeSessionEx(&open, &enc)) return false;
        NV_ENC_CAPS_PARAM caps{};
        caps.version = NV_ENC_CAPS_PARAM_VER;
        caps.capsToQuery = NV_ENC_CAPS_ASYNC_ENCODE_SUPPORT;
        int available = 0;
        if (api.nvEncGetEncodeCaps(enc, NV_ENC_CODEC_H264_GUID, &caps, &available) || !available) return false;
        init.version = NV_ENC_INITIALIZE_PARAMS_VER;
        init.encodeGUID = NV_ENC_CODEC_H264_GUID;
        init.presetGUID = NV_ENC_PRESET_P3_GUID;
        init.tuningInfo = NV_ENC_TUNING_INFO_ULTRA_LOW_LATENCY;
        init.encodeWidth = init.darWidth = init.maxEncodeWidth = w;
        init.encodeHeight = init.darHeight = init.maxEncodeHeight = h;
        init.frameRateNum = fps;
        init.frameRateDen = 1;
        init.enablePTD = init.enableEncodeAsync = 1;
        NV_ENC_PRESET_CONFIG preset{};
        preset.version = NV_ENC_PRESET_CONFIG_VER;
        preset.presetCfg.version = NV_ENC_CONFIG_VER;
        if (api.nvEncGetEncodePresetConfigEx(enc, init.encodeGUID, init.presetGUID, init.tuningInfo, &preset)) return false;
        config = preset.presetCfg;
        config.version = NV_ENC_CONFIG_VER;
        config.profileGUID = NV_ENC_H264_PROFILE_BASELINE_GUID;
        config.gopLength = fps * 2;
        config.frameIntervalP = 1;
        auto& rc = config.rcParams;
        rc.rateControlMode = NV_ENC_PARAMS_RC_CBR;
        rc.averageBitRate = rc.maxBitRate = bps;
        rc.vbvBufferSize = bps / 2;
        rc.vbvInitialDelay = rc.vbvBufferSize;
        rc.enableLookahead = rc.lookaheadDepth = 0;
        rc.zeroReorderDelay = 1;
        auto& avc = config.encodeCodecConfig.h264Config;
        avc.idrPeriod = config.gopLength;
        avc.repeatSPSPPS = 1;
        avc.entropyCodingMode = NV_ENC_H264_ENTROPY_CODING_MODE_CAVLC;
        init.encodeConfig = &config;
        if (api.nvEncInitializeEncoder(enc, &init)) return false;
        D3D11_TEXTURE2D_DESC stage{};
        stage.Width = init.encodeWidth;
        stage.Height = init.encodeHeight;
        stage.MipLevels = stage.ArraySize = stage.SampleDesc.Count = 1;
        stage.Format = DXGI_FORMAT_NV12;
        stage.Usage = D3D11_USAGE_STAGING;
        stage.CPUAccessFlags = D3D11_CPU_ACCESS_WRITE;
        if (FAILED(device->CreateTexture2D(&stage, nullptr, &staging))) return false;
        for (auto& s : slots) if (!create_slot(s)) return false;
        bytes.reserve(4194304);
        return true;
    }
};
}

extern "C" Session* relay_nv_create(IDXGIAdapter* adapter, int w, int h, int fps, int bps) noexcept {
    try {
        auto s = std::make_unique<Session>();
        return s->open(adapter, w, h, fps, bps) ? s.release() : nullptr;
    } catch (...) { return nullptr; }
}
extern "C" void relay_nv_destroy(Session* s) noexcept { delete s; }
extern "C" void relay_nv_key(Session* s) noexcept { s->refresh = true; }
extern "C" int relay_nv_rate(Session* s, int bps) noexcept {
    NV_ENC_RECONFIGURE_PARAMS change{};
    change.version = NV_ENC_RECONFIGURE_PARAMS_VER;
    change.reInitEncodeParams = s->init;
    auto next = s->config;
    next.rcParams.averageBitRate = next.rcParams.maxBitRate = bps;
    next.rcParams.vbvBufferSize = bps / 2;
    next.rcParams.vbvInitialDelay = next.rcParams.vbvBufferSize;
    change.reInitEncodeParams.encodeConfig = &next;
    if (s->api.nvEncReconfigureEncoder(s->enc, &change)) return -1;
    s->config = next;
    return 0;
}

static int encode_slot(Session* s, Slot& slot, long long pts) noexcept {
    const unsigned w = s->init.encodeWidth, h = s->init.encodeHeight;
    NV_ENC_MAP_INPUT_RESOURCE map{};
    map.version = NV_ENC_MAP_INPUT_RESOURCE_VER;
    map.registeredResource = slot.registered;
    if (s->api.nvEncMapInputResource(s->enc, &map)) return -1;
    slot.mapped = map.mappedResource;
    NV_ENC_PIC_PARAMS pic{};
    pic.version = NV_ENC_PIC_PARAMS_VER;
    pic.inputWidth = w;
    pic.inputHeight = h;
    pic.inputPitch = 0; // DirectX input resources supply their own surface pitch.
    pic.inputTimeStamp = pts;
    pic.inputDuration = 1000000 / s->init.frameRateNum;
    pic.inputBuffer = slot.mapped;
    pic.bufferFmt = map.mappedBufferFmt;
    pic.outputBitstream = slot.output;
    pic.completionEvent = slot.event;
    pic.pictureStruct = NV_ENC_PIC_STRUCT_FRAME;
    if (s->refresh) pic.encodePicFlags = NV_ENC_PIC_FLAG_FORCEIDR | NV_ENC_PIC_FLAG_OUTPUT_SPSPPS;
    auto result = s->api.nvEncEncodePicture(s->enc, &pic);
    if (result != NV_ENC_SUCCESS && result != NV_ENC_ERR_NEED_MORE_INPUT) {
        s->api.nvEncUnmapInputResource(s->enc, slot.mapped);
        slot.mapped = nullptr;
        return -1;
    }
    ++s->pending;
    s->refresh = false;
    return 0;
}

extern "C" int relay_nv_send(Session* s, const unsigned char* src, size_t len, long long pts) noexcept {
    const unsigned w = s->init.encodeWidth, h = s->init.encodeHeight;
    if (!src || len != size_t(w)*h*3/2 || pts < 0) return -1;
    if (s->pending == s->slots.size()) return 1; // bounded backpressure
    auto& slot = s->slots[(s->head + s->pending) % s->slots.size()];
    D3D11_MAPPED_SUBRESOURCE uploaded{};
    if (FAILED(s->context->Map(s->staging.Get(), 0, D3D11_MAP_WRITE, 0, &uploaded)) ||
        !uploaded.pData || uploaded.RowPitch < w) {
        return -1;
    }
    auto* dst = static_cast<unsigned char*>(uploaded.pData);
    for (unsigned y = 0; y < h; ++y) {
        std::memcpy(dst + size_t(y) * uploaded.RowPitch, src + size_t(y) * w, w);
    }
    const unsigned char* src_uv = src + size_t(w) * h;
    unsigned char* dst_uv = dst + size_t(h) * uploaded.RowPitch;
    for (unsigned y = 0; y < h / 2; ++y) {
        std::memcpy(dst_uv + size_t(y) * uploaded.RowPitch, src_uv + size_t(y) * w, w);
    }
    s->context->Unmap(s->staging.Get(), 0);
    s->context->CopyResource(slot.texture.Get(), s->staging.Get());
    return encode_slot(s, slot, pts);
}

extern "C" int relay_nv_texture(Session* s, ID3D11Texture2D* src, long long pts,
                               unsigned char* pixels, size_t bytes, UINT pw, UINT ph) noexcept {
    if (pts < 0) return -1;
    if (s->pending == s->slots.size()) return 1;
    auto& slot = s->slots[(s->head + s->pending) % s->slots.size()];
    if (!s->frames.transfer(s->device.Get(), src, slot.texture.Get(), s->init.encodeWidth,
                            s->init.encodeHeight, pixels, bytes, pw, ph)) return 2;
    return encode_slot(s, slot, pts);
}

extern "C" int relay_nv_poll(Session* s, const unsigned char** ptr, long long* pts) noexcept {
    if (!s->pending) return 0;
    auto& slot = s->slots[s->head];
    auto ready = WaitForSingleObject(slot.event, 0);
    if (ready == WAIT_TIMEOUT) return 0;
    if (ready != WAIT_OBJECT_0) return -1;
    NV_ENC_LOCK_BITSTREAM lock{};
    lock.version = NV_ENC_LOCK_BITSTREAM_VER;
    lock.outputBitstream = slot.output;
    if (s->api.nvEncLockBitstream(s->enc, &lock)) return -1;
    auto n = lock.bitstreamSizeInBytes;
    auto data = static_cast<const unsigned char*>(lock.bitstreamBufferPtr);
    bool valid = n && n <= 4194304 && data && lock.outputTimeStamp <= INT64_MAX;
    if (valid) s->bytes.assign(data, data + n);
    if (s->api.nvEncUnlockBitstream(s->enc, slot.output) || !valid) return -1;
    if (s->api.nvEncUnmapInputResource(s->enc, slot.mapped)) return -1;
    slot.mapped = nullptr;
    --s->pending;
    s->head = (s->head + 1) % s->slots.size();
    *ptr = s->bytes.data();
    *pts = static_cast<long long>(lock.outputTimeStamp);
    return int(n);
}
