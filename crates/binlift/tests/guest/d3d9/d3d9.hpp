// As much of Direct3D 9 as the test needs, without the Windows SDK. The classes
// have the methods of the real ones in their order; what the test does not call
// has no parameters here.
#pragma once
typedef unsigned U;
typedef unsigned short W;
typedef unsigned char B;
typedef long H;
#define SC __stdcall
#define X(name) virtual H SC name() = 0;

struct Unknown {
    virtual H SC QueryInterface(const void *, void **) = 0;
    virtual U SC AddRef() = 0;
    virtual U SC Release() = 0;
};
struct Rect { long left, top, right, bottom; };
struct Box { U left, top, right, bottom, front, back; };
struct Locked { int pitch; void *bits; };
struct LockedBox { int row, slice; void *bits; };
struct Viewport { U x, y, width, height; float near, far; };
struct Color { float r, g, b, a; };
struct Material { Color diffuse, ambient, specular, emissive; float power; };
struct Light { U type; Color diffuse, specular, ambient; float position[3], direction[3], range, falloff, a0, a1, a2, theta, phi; };
struct Element { W stream, offset; B type, method, usage, index; };
struct SurfaceDesc { U format, type, usage, pool, samples, quality, width, height; };
struct Parameters { U width, height, format, count, samples, quality, swap; void *window; int windowed, depth; U depth_format, flags, refresh, interval; };

struct Device;
struct Resource : Unknown {
    virtual H SC GetDevice(Device **) = 0;
    X(SetPrivateData) X(GetPrivateData) X(FreePrivateData) X(SetPriority) X(GetPriority)
    virtual void SC PreLoad() = 0;
    virtual U SC GetType() = 0;
};
struct Surface : Resource {
    virtual H SC GetContainer(const void *, void **) = 0;
    virtual H SC GetDesc(SurfaceDesc *) = 0;
    virtual H SC LockRect(Locked *, const Rect *, U) = 0;
    virtual H SC UnlockRect() = 0;
};
struct BaseTexture : Resource {
    virtual U SC SetLOD(U) = 0;
    virtual U SC GetLOD() = 0;
    virtual U SC GetLevelCount() = 0;
    virtual H SC SetAutoGenFilterType(U) = 0;
    virtual U SC GetAutoGenFilterType() = 0;
    virtual void SC GenerateMipSubLevels() = 0;
    virtual H SC GetLevelDesc(U, void *) = 0;
};
struct Texture : BaseTexture {
    virtual H SC GetSurfaceLevel(U, Surface **) = 0;
    virtual H SC LockRect(U, Locked *, const Rect *, U) = 0;
    virtual H SC UnlockRect(U) = 0;
};
struct CubeTexture : BaseTexture {
    virtual H SC GetCubeMapSurface(U, U, Surface **) = 0;
    virtual H SC LockRect(U, U, Locked *, const Rect *, U) = 0;
    virtual H SC UnlockRect(U, U) = 0;
};
struct VolumeTexture : BaseTexture {
    virtual H SC GetVolumeLevel(U, void **) = 0;
    virtual H SC LockBox(U, LockedBox *, const Box *, U) = 0;
    virtual H SC UnlockBox(U) = 0;
};
struct Buffer : Resource {
    virtual H SC Lock(U, U, void **, U) = 0;
    virtual H SC Unlock() = 0;
};
struct StateBlock : Unknown {
    virtual H SC GetDevice(Device **) = 0;
    virtual H SC Capture() = 0;
    virtual H SC Apply() = 0;
};
struct Query : Unknown {
    virtual H SC GetDevice(Device **) = 0;
    virtual U SC GetType() = 0;
    virtual U SC GetDataSize() = 0;
    virtual H SC Issue(U) = 0;
    virtual H SC GetData(void *, U, U) = 0;
};
struct Device : Unknown {
    virtual H SC TestCooperativeLevel() = 0;
    X(GetAvailableTextureMem) X(EvictManagedResources) X(GetDirect3D) X(GetDeviceCaps) X(GetDisplayMode) X(GetCreationParameters)
    X(SetCursorProperties) X(SetCursorPosition) X(ShowCursor) X(CreateAdditionalSwapChain) X(GetSwapChain) X(GetNumberOfSwapChains)
    virtual H SC Reset(Parameters *) = 0;
    virtual H SC Present(const Rect *, const Rect *, void *, const void *) = 0;
    virtual H SC GetBackBuffer(U, U, U, Surface **) = 0;
    X(GetRasterStatus) X(SetDialogBoxMode) X(SetGammaRamp) X(GetGammaRamp)
    virtual H SC CreateTexture(U, U, U, U, U, U, Texture **, void *) = 0;
    virtual H SC CreateVolumeTexture(U, U, U, U, U, U, U, VolumeTexture **, void *) = 0;
    virtual H SC CreateCubeTexture(U, U, U, U, U, CubeTexture **, void *) = 0;
    virtual H SC CreateVertexBuffer(U, U, U, U, Buffer **, void *) = 0;
    virtual H SC CreateIndexBuffer(U, U, U, U, Buffer **, void *) = 0;
    virtual H SC CreateRenderTarget(U, U, U, U, U, int, Surface **, void *) = 0;
    virtual H SC CreateDepthStencilSurface(U, U, U, U, U, int, Surface **, void *) = 0;
    virtual H SC UpdateSurface(Surface *, const Rect *, Surface *, const long *) = 0;
    virtual H SC UpdateTexture(BaseTexture *, BaseTexture *) = 0;
    virtual H SC GetRenderTargetData(Surface *, Surface *) = 0;
    X(GetFrontBufferData)
    virtual H SC StretchRect(Surface *, const Rect *, Surface *, const Rect *, U) = 0;
    virtual H SC ColorFill(Surface *, const Rect *, U) = 0;
    virtual H SC CreateOffscreenPlainSurface(U, U, U, U, Surface **, void *) = 0;
    virtual H SC SetRenderTarget(U, Surface *) = 0;
    virtual H SC GetRenderTarget(U, Surface **) = 0;
    virtual H SC SetDepthStencilSurface(Surface *) = 0;
    virtual H SC GetDepthStencilSurface(Surface **) = 0;
    virtual H SC BeginScene() = 0;
    virtual H SC EndScene() = 0;
    virtual H SC Clear(U, const Rect *, U, U, float, U) = 0;
    virtual H SC SetTransform(U, const float *) = 0;
    virtual H SC GetTransform(U, float *) = 0;
    virtual H SC MultiplyTransform(U, const float *) = 0;
    virtual H SC SetViewport(const Viewport *) = 0;
    virtual H SC GetViewport(Viewport *) = 0;
    virtual H SC SetMaterial(const Material *) = 0;
    virtual H SC GetMaterial(Material *) = 0;
    virtual H SC SetLight(U, const Light *) = 0;
    virtual H SC GetLight(U, Light *) = 0;
    virtual H SC LightEnable(U, int) = 0;
    virtual H SC GetLightEnable(U, int *) = 0;
    virtual H SC SetClipPlane(U, const float *) = 0;
    virtual H SC GetClipPlane(U, float *) = 0;
    virtual H SC SetRenderState(U, U) = 0;
    virtual H SC GetRenderState(U, U *) = 0;
    virtual H SC CreateStateBlock(U, StateBlock **) = 0;
    virtual H SC BeginStateBlock() = 0;
    virtual H SC EndStateBlock(StateBlock **) = 0;
    X(SetClipStatus) X(GetClipStatus)
    virtual H SC GetTexture(U, BaseTexture **) = 0;
    virtual H SC SetTexture(U, BaseTexture *) = 0;
    virtual H SC GetTextureStageState(U, U, U *) = 0;
    virtual H SC SetTextureStageState(U, U, U) = 0;
    virtual H SC GetSamplerState(U, U, U *) = 0;
    virtual H SC SetSamplerState(U, U, U) = 0;
    X(ValidateDevice) X(SetPaletteEntries) X(GetPaletteEntries) X(SetCurrentTexturePalette) X(GetCurrentTexturePalette)
    virtual H SC SetScissorRect(const Rect *) = 0;
    virtual H SC GetScissorRect(Rect *) = 0;
    X(SetSoftwareVertexProcessing) X(GetSoftwareVertexProcessing) X(SetNPatchMode) X(GetNPatchMode)
    virtual H SC DrawPrimitive(U, U, U) = 0;
    virtual H SC DrawIndexedPrimitive(U, int, U, U, U, U) = 0;
    virtual H SC DrawPrimitiveUP(U, U, const void *, U) = 0;
    virtual H SC DrawIndexedPrimitiveUP(U, U, U, U, const void *, U, const void *, U) = 0;
    X(ProcessVertices)
    virtual H SC CreateVertexDeclaration(const Element *, Unknown **) = 0;
    virtual H SC SetVertexDeclaration(Unknown *) = 0;
    virtual H SC GetVertexDeclaration(Unknown **) = 0;
    virtual H SC SetFVF(U) = 0;
    virtual H SC GetFVF(U *) = 0;
    virtual H SC CreateVertexShader(const unsigned *, Unknown **) = 0;
    virtual H SC SetVertexShader(Unknown *) = 0;
    virtual H SC GetVertexShader(Unknown **) = 0;
    virtual H SC SetVertexShaderConstantF(U, const float *, U) = 0;
    virtual H SC GetVertexShaderConstantF(U, float *, U) = 0;
    virtual H SC SetVertexShaderConstantI(U, const int *, U) = 0;
    virtual H SC GetVertexShaderConstantI(U, int *, U) = 0;
    virtual H SC SetVertexShaderConstantB(U, const int *, U) = 0;
    virtual H SC GetVertexShaderConstantB(U, int *, U) = 0;
    virtual H SC SetStreamSource(U, Buffer *, U, U) = 0;
    virtual H SC GetStreamSource(U, Buffer **, U *, U *) = 0;
    virtual H SC SetStreamSourceFreq(U, U) = 0;
    virtual H SC GetStreamSourceFreq(U, U *) = 0;
    virtual H SC SetIndices(Buffer *) = 0;
    virtual H SC GetIndices(Buffer **) = 0;
    virtual H SC CreatePixelShader(const unsigned *, Unknown **) = 0;
    virtual H SC SetPixelShader(Unknown *) = 0;
    virtual H SC GetPixelShader(Unknown **) = 0;
    virtual H SC SetPixelShaderConstantF(U, const float *, U) = 0;
    virtual H SC GetPixelShaderConstantF(U, float *, U) = 0;
    X(SetPixelShaderConstantI) X(GetPixelShaderConstantI) X(SetPixelShaderConstantB) X(GetPixelShaderConstantB)
    X(DrawRectPatch) X(DrawTriPatch) X(DeletePatch)
    virtual H SC CreateQuery(U, Query **) = 0;
};
struct Direct3D : Unknown {
    X(RegisterSoftwareDevice)
    virtual U SC GetAdapterCount() = 0;
    X(GetAdapterIdentifier) X(GetAdapterModeCount) X(EnumAdapterModes) X(GetAdapterDisplayMode) X(CheckDeviceType)
    virtual H SC CheckDeviceFormat(U, U, U, U, U, U) = 0;
    X(CheckDeviceMultiSampleType) X(CheckDepthStencilMatch) X(CheckDeviceFormatConversion)
    virtual H SC GetDeviceCaps(U, U, void *) = 0;
    X(GetAdapterMonitor)
    virtual H SC CreateDevice(U, U, void *, U, Parameters *, Device **) = 0;
};
