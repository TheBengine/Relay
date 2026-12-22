// SPDX-License-Identifier: AGPL-3.0-or-later
#pragma once
#include <d3d11.h>
#include <wrl/client.h>
#include <cstdint>

namespace relay_gpu {
using Microsoft::WRL::ComPtr;

// The capture thread leases a slot until Rust drops its last queued frame.
// The keyed mutex also orders the commands submitted on two distinct devices.
struct SharedLock {
    ComPtr<IDXGIKeyedMutex> key;
    bool held = false;
    bool acquire(ID3D11Texture2D* tex) {
        return held = SUCCEEDED(tex->QueryInterface(IID_PPV_ARGS(&key))) &&
                      key->AcquireSync(0, 5) == S_OK;
    }
    bool release() {
        held = false;
        return key->ReleaseSync(0) == S_OK;
    }
    ~SharedLock() { if (held) release(); }
};

struct Processor {
    ComPtr<ID3D11VideoProcessorEnumerator> formats;
    ComPtr<ID3D11VideoProcessor> engine;
    ComPtr<ID3D11Texture2D> output, staging;
    ComPtr<ID3D11VideoProcessorOutputView> target;
    UINT iw = 0, ih = 0, ow = 0, oh = 0;

    bool configure(ID3D11Device* dev, ID3D11VideoDevice* video, UINT w, UINT h,
                   UINT width, UINT height, bool preview) {
        D3D11_VIDEO_PROCESSOR_CONTENT_DESC info{};
        info.InputFrameFormat = D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE;
        info.InputWidth = w; info.InputHeight = h;
        info.OutputWidth = width; info.OutputHeight = height;
        info.InputFrameRate = info.OutputFrameRate = {60, 1};
        info.Usage = D3D11_VIDEO_USAGE_PLAYBACK_NORMAL;
        if (FAILED(video->CreateVideoProcessorEnumerator(&info, &formats)) ||
            FAILED(video->CreateVideoProcessor(formats.Get(), 0, &engine))) return false;
        D3D11_TEXTURE2D_DESC desc{};
        desc.Width = width; desc.Height = height;
        desc.Format = preview ? DXGI_FORMAT_B8G8R8A8_UNORM : DXGI_FORMAT_NV12;
        desc.MipLevels = desc.ArraySize = desc.SampleDesc.Count = 1;
        desc.BindFlags = D3D11_BIND_RENDER_TARGET;
        D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC view{};
        view.ViewDimension = D3D11_VPOV_DIMENSION_TEXTURE2D;
        if (FAILED(dev->CreateTexture2D(&desc, nullptr, &output)) ||
            FAILED(video->CreateVideoProcessorOutputView(output.Get(), formats.Get(), &view, &target)))
            return false;
        if (preview) {
            desc.Usage = D3D11_USAGE_STAGING;
            desc.BindFlags = 0;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ;
            if (FAILED(dev->CreateTexture2D(&desc, nullptr, &staging))) return false;
        }
        iw = w; ih = h; ow = width; oh = height;
        return true;
    }

    bool scale(ID3D11Device* dev, ID3D11DeviceContext* ctx, ID3D11Texture2D* input,
               UINT w, UINT h, UINT width, UINT height, bool preview) {
        ComPtr<ID3D11VideoDevice> video;
        ComPtr<ID3D11VideoContext> context;
        if (FAILED(dev->QueryInterface(IID_PPV_ARGS(&video))) || FAILED(ctx->QueryInterface(IID_PPV_ARGS(&context))))
            return false;
        if (iw != w || ih != h || ow != width || oh != height) {
            *this = Processor{};
            if (!configure(dev, video.Get(), w, h, width, height, preview)) return false;
        }
        D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC desc{};
        desc.ViewDimension = D3D11_VPIV_DIMENSION_TEXTURE2D;
        ComPtr<ID3D11VideoProcessorInputView> source;
        if (FAILED(video->CreateVideoProcessorInputView(input, formats.Get(), &desc, &source))) return false;
        context->VideoProcessorSetStreamAutoProcessingMode(engine.Get(), 0, FALSE);
        context->VideoProcessorSetStreamFrameFormat(engine.Get(), 0, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE);
        D3D11_VIDEO_PROCESSOR_STREAM stream{};
        stream.Enable = TRUE;
        stream.pInputSurface = source.Get();
        return SUCCEEDED(context->VideoProcessorBlt(engine.Get(), target.Get(), 0, 1, &stream));
    }
};

struct Frames {
    Processor video, preview;
    bool transfer(ID3D11Device* dev, ID3D11Texture2D* shared, ID3D11Texture2D* dst,
                  UINT width, UINT height, unsigned char* pixels, size_t bytes, UINT pw, UINT ph) {
        if (!shared || !dst || (pixels && (!pw || !ph || pw > 960 || ph > 540 || bytes != size_t(pw)*ph*4)))
            return false;
        D3D11_TEXTURE2D_DESC desc{};
        dst->GetDesc(&desc);
        if (desc.Format != DXGI_FORMAT_NV12 || desc.Width != width || desc.Height != height ||
            desc.ArraySize != 1 || desc.MipLevels != 1 || desc.SampleDesc.Count != 1) return false;
        ComPtr<IDXGIResource> resource;
        HANDLE handle = nullptr;
        ComPtr<ID3D11Texture2D> input;
        if (FAILED(shared->QueryInterface(IID_PPV_ARGS(&resource))) ||
            FAILED(resource->GetSharedHandle(&handle)) ||
            FAILED(dev->OpenSharedResource(handle, IID_PPV_ARGS(&input)))) return false;
        input->GetDesc(&desc);
        ComPtr<ID3D11DeviceContext> ctx;
        dev->GetImmediateContext(&ctx);
        SharedLock lock;
        if (!lock.acquire(input.Get()) ||
            !video.scale(dev, ctx.Get(), input.Get(), desc.Width, desc.Height, width, height, false)) return false;
        ctx->CopyResource(dst, video.output.Get());
        if (pixels && !preview.scale(dev, ctx.Get(), input.Get(), desc.Width, desc.Height, pw, ph, true))
            return false;
        if (!lock.release()) return false;
        if (!pixels) return true;
        // Only a visible, reduced preview crosses to CPU memory.
        ctx->CopyResource(preview.staging.Get(), preview.output.Get());
        D3D11_MAPPED_SUBRESOURCE map{};
        if (FAILED(ctx->Map(preview.staging.Get(), 0, D3D11_MAP_READ, 0, &map))) return false;
        const bool valid = map.pData && map.RowPitch >= pw*4;
        if (valid) for (UINT y=0; y<ph; ++y) {
            auto row = static_cast<const unsigned char*>(map.pData) + size_t(y)*map.RowPitch;
            for (UINT x=0; x<pw; ++x, row+=4, pixels+=4) {
                pixels[0]=row[2]; pixels[1]=row[1]; pixels[2]=row[0]; pixels[3]=255;
            }
        }
        ctx->Unmap(preview.staging.Get(), 0);
        return valid;
    }
};
}
