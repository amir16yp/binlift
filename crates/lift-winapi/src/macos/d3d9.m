// Direct3D 9 on Metal.
//
// An interface is a table of functions, and a program calls through it. Each
// table here holds the same entries that GetProcAddress gives out, one for each
// `//=` line, so the calls arrive like any other call of Windows.
//
// What is not written yet says so by name and fails with E_NOTIMPL.
#include "windows_api.h"
#import <Metal/Metal.h>

#ifndef BL32
extern void *bl_function(const char *) __asm("_process.gl_function");
#else
#define bl_function(name) ((void *)0)
#endif
extern void *w_window_surface(handle);

#define E_NOTIMPL 0x80004001
#define INVALIDCALL 0x8876086c
#define NOTAVAILABLE 0x8876086a
#define ONCE(...) do { static bool said; if (!said) said = true, fprintf(stderr, "d3d9: " __VA_ARGS__); } while (0)

//= ptr Direct3DCreate9(i32)
//= i32 D3DPERF_BeginEvent(i32, ptr) => 0
//= i32 D3DPERF_EndEvent() => 0
//= i32 D3DPERF_GetStatus() => 0
//= void D3DPERF_SetMarker(i32, ptr) => 0
//= void D3DPERF_SetOptions(i32) => 0


// ---- The methods ------------------------------------------------------------

//= i32 IDirect3D9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3D9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3D9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3D9_RegisterSoftwareDevice(ptr)
//= i32 IDirect3D9_GetAdapterCount(ptr) = w_IDirect3D9_GetAdapterCount
//= i32 IDirect3D9_GetAdapterIdentifier(ptr, i32, i32, ptr) = w_IDirect3D9_GetAdapterIdentifier
//= i32 IDirect3D9_GetAdapterModeCount(ptr, i32, i32) = w_IDirect3D9_GetAdapterModeCount
//= i32 IDirect3D9_EnumAdapterModes(ptr, i32, i32, i32, ptr) = w_IDirect3D9_EnumAdapterModes
//= i32 IDirect3D9_GetAdapterDisplayMode(ptr, i32, ptr) = w_IDirect3D9_GetAdapterDisplayMode
//= i32 IDirect3D9_CheckDeviceType(ptr, i32, i32, i32, i32, i32) = w_IDirect3D9_CheckDeviceType
//= i32 IDirect3D9_CheckDeviceFormat(ptr, i32, i32, i32, i32, i32, i32) = w_IDirect3D9_CheckDeviceFormat
//= i32 IDirect3D9_CheckDeviceMultiSampleType(ptr, i32, i32, i32, i32, i32, ptr) = w_IDirect3D9_CheckDeviceMultiSampleType
//= i32 IDirect3D9_CheckDepthStencilMatch(ptr, i32, i32, i32, i32, i32) = w_IDirect3D9_CheckDepthStencilMatch
//= i32 IDirect3D9_CheckDeviceFormatConversion(ptr, i32, i32, i32, i32) = w_IDirect3D9_CheckDeviceFormatConversion
//= i32 IDirect3D9_GetDeviceCaps(ptr, i32, i32, ptr) = w_IDirect3D9_GetDeviceCaps
//= i64 IDirect3D9_GetAdapterMonitor(ptr, i32) = w_IDirect3D9_GetAdapterMonitor
//= i32 IDirect3D9_CreateDevice(ptr, i32, i32, i64, i32, ptr, ptr) = w_IDirect3D9_CreateDevice
//= i32 IDirect3DDevice9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DDevice9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DDevice9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DDevice9_TestCooperativeLevel(ptr) = w_IDirect3DDevice9_TestCooperativeLevel
//= i32 IDirect3DDevice9_GetAvailableTextureMem(ptr) = w_IDirect3DDevice9_GetAvailableTextureMem
//= i32 IDirect3DDevice9_EvictManagedResources(ptr) = w_IDirect3DDevice9_EvictManagedResources
//= i32 IDirect3DDevice9_GetDirect3D(ptr, ptr) = w_IDirect3DDevice9_GetDirect3D
//= i32 IDirect3DDevice9_GetDeviceCaps(ptr, ptr) = w_IDirect3DDevice9_GetDeviceCaps
//= i32 IDirect3DDevice9_GetDisplayMode(ptr, i32, ptr) = w_IDirect3DDevice9_GetDisplayMode
//= i32 IDirect3DDevice9_GetCreationParameters(ptr)
//= i32 IDirect3DDevice9_SetCursorProperties(ptr)
//= void IDirect3DDevice9_SetCursorPosition(ptr, i32, i32, i32) = w_IDirect3DDevice9_SetCursorPosition
//= i32 IDirect3DDevice9_ShowCursor(ptr, i32) = w_IDirect3DDevice9_ShowCursor
//= i32 IDirect3DDevice9_CreateAdditionalSwapChain(ptr)
//= i32 IDirect3DDevice9_GetSwapChain(ptr)
//= i32 IDirect3DDevice9_GetNumberOfSwapChains(ptr)
//= i32 IDirect3DDevice9_Reset(ptr, ptr) = w_IDirect3DDevice9_Reset
//= i32 IDirect3DDevice9_Present(ptr, ptr, ptr, i64, ptr) = w_IDirect3DDevice9_Present
//= i32 IDirect3DDevice9_GetBackBuffer(ptr, i32, i32, i32, ptr) = w_IDirect3DDevice9_GetBackBuffer
//= i32 IDirect3DDevice9_GetRasterStatus(ptr)
//= i32 IDirect3DDevice9_SetDialogBoxMode(ptr, i32) = w_IDirect3DDevice9_SetDialogBoxMode
//= void IDirect3DDevice9_SetGammaRamp(ptr, i32, i32, ptr) = w_IDirect3DDevice9_SetGammaRamp
//= i32 IDirect3DDevice9_GetGammaRamp(ptr)
//= i32 IDirect3DDevice9_CreateTexture(ptr, i32, i32, i32, i32, i32, i32, ptr, ptr) = w_IDirect3DDevice9_CreateTexture
//= i32 IDirect3DDevice9_CreateVolumeTexture(ptr)
//= i32 IDirect3DDevice9_CreateCubeTexture(ptr)
//= i32 IDirect3DDevice9_CreateVertexBuffer(ptr, i32, i32, i32, i32, ptr, ptr) = w_IDirect3DDevice9_CreateVertexBuffer
//= i32 IDirect3DDevice9_CreateIndexBuffer(ptr, i32, i32, i32, i32, ptr, ptr) = w_IDirect3DDevice9_CreateIndexBuffer
//= i32 IDirect3DDevice9_CreateRenderTarget(ptr)
//= i32 IDirect3DDevice9_CreateDepthStencilSurface(ptr, i32, i32, i32, i32, i32, i32, ptr, ptr) = w_IDirect3DDevice9_CreateDepthStencilSurface
//= i32 IDirect3DDevice9_UpdateSurface(ptr)
//= i32 IDirect3DDevice9_UpdateTexture(ptr)
//= i32 IDirect3DDevice9_GetRenderTargetData(ptr, ptr, ptr) = w_IDirect3DDevice9_GetRenderTargetData
//= i32 IDirect3DDevice9_GetFrontBufferData(ptr)
//= i32 IDirect3DDevice9_StretchRect(ptr)
//= i32 IDirect3DDevice9_ColorFill(ptr)
//= i32 IDirect3DDevice9_CreateOffscreenPlainSurface(ptr, i32, i32, i32, i32, ptr, ptr) = w_IDirect3DDevice9_CreateOffscreenPlainSurface
//= i32 IDirect3DDevice9_SetRenderTarget(ptr, i32, ptr) = w_IDirect3DDevice9_SetRenderTarget
//= i32 IDirect3DDevice9_GetRenderTarget(ptr, i32, ptr) = w_IDirect3DDevice9_GetRenderTarget
//= i32 IDirect3DDevice9_SetDepthStencilSurface(ptr, ptr) = w_IDirect3DDevice9_SetDepthStencilSurface
//= i32 IDirect3DDevice9_GetDepthStencilSurface(ptr, ptr) = w_IDirect3DDevice9_GetDepthStencilSurface
//= i32 IDirect3DDevice9_BeginScene(ptr) = w_IDirect3DDevice9_BeginScene
//= i32 IDirect3DDevice9_EndScene(ptr) = w_IDirect3DDevice9_EndScene
//= i32 IDirect3DDevice9_Clear(ptr, i32, ptr, i32, i32, float, i32) = w_IDirect3DDevice9_Clear
//= i32 IDirect3DDevice9_SetTransform(ptr, i32, ptr) = w_IDirect3DDevice9_SetTransform
//= i32 IDirect3DDevice9_GetTransform(ptr, i32, ptr) = w_IDirect3DDevice9_GetTransform
//= i32 IDirect3DDevice9_MultiplyTransform(ptr, i32, ptr) = w_IDirect3DDevice9_MultiplyTransform
//= i32 IDirect3DDevice9_SetViewport(ptr, ptr) = w_IDirect3DDevice9_SetViewport
//= i32 IDirect3DDevice9_GetViewport(ptr, ptr) = w_IDirect3DDevice9_GetViewport
//= i32 IDirect3DDevice9_SetMaterial(ptr, ptr) = w_IDirect3DDevice9_SetMaterial
//= i32 IDirect3DDevice9_GetMaterial(ptr)
//= i32 IDirect3DDevice9_SetLight(ptr, i32, ptr) = w_IDirect3DDevice9_SetLight
//= i32 IDirect3DDevice9_GetLight(ptr)
//= i32 IDirect3DDevice9_LightEnable(ptr, i32, i32) = w_IDirect3DDevice9_LightEnable
//= i32 IDirect3DDevice9_GetLightEnable(ptr)
//= i32 IDirect3DDevice9_SetClipPlane(ptr)
//= i32 IDirect3DDevice9_GetClipPlane(ptr)
//= i32 IDirect3DDevice9_SetRenderState(ptr, i32, i32) = w_IDirect3DDevice9_SetRenderState
//= i32 IDirect3DDevice9_GetRenderState(ptr, i32, ptr) = w_IDirect3DDevice9_GetRenderState
//= i32 IDirect3DDevice9_CreateStateBlock(ptr)
//= i32 IDirect3DDevice9_BeginStateBlock(ptr)
//= i32 IDirect3DDevice9_EndStateBlock(ptr)
//= i32 IDirect3DDevice9_SetClipStatus(ptr)
//= i32 IDirect3DDevice9_GetClipStatus(ptr)
//= i32 IDirect3DDevice9_GetTexture(ptr, i32, ptr) = w_IDirect3DDevice9_GetTexture
//= i32 IDirect3DDevice9_SetTexture(ptr, i32, ptr) = w_IDirect3DDevice9_SetTexture
//= i32 IDirect3DDevice9_GetTextureStageState(ptr, i32, i32, ptr) = w_IDirect3DDevice9_GetTextureStageState
//= i32 IDirect3DDevice9_SetTextureStageState(ptr, i32, i32, i32) = w_IDirect3DDevice9_SetTextureStageState
//= i32 IDirect3DDevice9_GetSamplerState(ptr, i32, i32, ptr) = w_IDirect3DDevice9_GetSamplerState
//= i32 IDirect3DDevice9_SetSamplerState(ptr, i32, i32, i32) = w_IDirect3DDevice9_SetSamplerState
//= i32 IDirect3DDevice9_ValidateDevice(ptr, ptr) = w_IDirect3DDevice9_ValidateDevice
//= i32 IDirect3DDevice9_SetPaletteEntries(ptr)
//= i32 IDirect3DDevice9_GetPaletteEntries(ptr)
//= i32 IDirect3DDevice9_SetCurrentTexturePalette(ptr)
//= i32 IDirect3DDevice9_GetCurrentTexturePalette(ptr)
//= i32 IDirect3DDevice9_SetScissorRect(ptr, ptr) = w_IDirect3DDevice9_SetScissorRect
//= i32 IDirect3DDevice9_GetScissorRect(ptr, ptr) = w_IDirect3DDevice9_GetScissorRect
//= i32 IDirect3DDevice9_SetSoftwareVertexProcessing(ptr, i32) = w_IDirect3DDevice9_SetSoftwareVertexProcessing
//= i32 IDirect3DDevice9_GetSoftwareVertexProcessing(ptr)
//= i32 IDirect3DDevice9_SetNPatchMode(ptr)
//= i32 IDirect3DDevice9_GetNPatchMode(ptr)
//= i32 IDirect3DDevice9_DrawPrimitive(ptr, i32, i32, i32) = w_IDirect3DDevice9_DrawPrimitive
//= i32 IDirect3DDevice9_DrawIndexedPrimitive(ptr, i32, i32, i32, i32, i32, i32) = w_IDirect3DDevice9_DrawIndexedPrimitive
//= i32 IDirect3DDevice9_DrawPrimitiveUP(ptr, i32, i32, ptr, i32) = w_IDirect3DDevice9_DrawPrimitiveUP
//= i32 IDirect3DDevice9_DrawIndexedPrimitiveUP(ptr, i32, i32, i32, i32, ptr, i32, ptr, i32) = w_IDirect3DDevice9_DrawIndexedPrimitiveUP
//= i32 IDirect3DDevice9_ProcessVertices(ptr)
//= i32 IDirect3DDevice9_CreateVertexDeclaration(ptr, ptr, ptr) = w_IDirect3DDevice9_CreateVertexDeclaration
//= i32 IDirect3DDevice9_SetVertexDeclaration(ptr, ptr) = w_IDirect3DDevice9_SetVertexDeclaration
//= i32 IDirect3DDevice9_GetVertexDeclaration(ptr)
//= i32 IDirect3DDevice9_SetFVF(ptr, i32) = w_IDirect3DDevice9_SetFVF
//= i32 IDirect3DDevice9_GetFVF(ptr, ptr) = w_IDirect3DDevice9_GetFVF
//= i32 IDirect3DDevice9_CreateVertexShader(ptr, ptr, ptr) = w_IDirect3DDevice9_CreateVertexShader
//= i32 IDirect3DDevice9_SetVertexShader(ptr, ptr) = w_IDirect3DDevice9_SetVertexShader
//= i32 IDirect3DDevice9_GetVertexShader(ptr)
//= i32 IDirect3DDevice9_SetVertexShaderConstantF(ptr, i32, ptr, i32) = w_IDirect3DDevice9_SetVertexShaderConstantF
//= i32 IDirect3DDevice9_GetVertexShaderConstantF(ptr)
//= i32 IDirect3DDevice9_SetVertexShaderConstantI(ptr, i32, ptr, i32) = w_IDirect3DDevice9_SetVertexShaderConstantI
//= i32 IDirect3DDevice9_GetVertexShaderConstantI(ptr)
//= i32 IDirect3DDevice9_SetVertexShaderConstantB(ptr, i32, ptr, i32) = w_IDirect3DDevice9_SetVertexShaderConstantB
//= i32 IDirect3DDevice9_GetVertexShaderConstantB(ptr)
//= i32 IDirect3DDevice9_SetStreamSource(ptr, i32, ptr, i32, i32) = w_IDirect3DDevice9_SetStreamSource
//= i32 IDirect3DDevice9_GetStreamSource(ptr)
//= i32 IDirect3DDevice9_SetStreamSourceFreq(ptr)
//= i32 IDirect3DDevice9_GetStreamSourceFreq(ptr)
//= i32 IDirect3DDevice9_SetIndices(ptr, ptr) = w_IDirect3DDevice9_SetIndices
//= i32 IDirect3DDevice9_GetIndices(ptr)
//= i32 IDirect3DDevice9_CreatePixelShader(ptr, ptr, ptr) = w_IDirect3DDevice9_CreatePixelShader
//= i32 IDirect3DDevice9_SetPixelShader(ptr, ptr) = w_IDirect3DDevice9_SetPixelShader
//= i32 IDirect3DDevice9_GetPixelShader(ptr)
//= i32 IDirect3DDevice9_SetPixelShaderConstantF(ptr, i32, ptr, i32) = w_IDirect3DDevice9_SetPixelShaderConstantF
//= i32 IDirect3DDevice9_GetPixelShaderConstantF(ptr)
//= i32 IDirect3DDevice9_SetPixelShaderConstantI(ptr, i32, ptr, i32) = w_IDirect3DDevice9_SetPixelShaderConstantI
//= i32 IDirect3DDevice9_GetPixelShaderConstantI(ptr)
//= i32 IDirect3DDevice9_SetPixelShaderConstantB(ptr, i32, ptr, i32) = w_IDirect3DDevice9_SetPixelShaderConstantB
//= i32 IDirect3DDevice9_GetPixelShaderConstantB(ptr)
//= i32 IDirect3DDevice9_DrawRectPatch(ptr)
//= i32 IDirect3DDevice9_DrawTriPatch(ptr)
//= i32 IDirect3DDevice9_DeletePatch(ptr)
//= i32 IDirect3DDevice9_CreateQuery(ptr, i32, ptr) = w_IDirect3DDevice9_CreateQuery
//= i32 IDirect3DVertexBuffer9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DVertexBuffer9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DVertexBuffer9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DVertexBuffer9_GetDevice(ptr)
//= i32 IDirect3DVertexBuffer9_SetPrivateData(ptr)
//= i32 IDirect3DVertexBuffer9_GetPrivateData(ptr)
//= i32 IDirect3DVertexBuffer9_FreePrivateData(ptr)
//= i32 IDirect3DVertexBuffer9_SetPriority(ptr)
//= i32 IDirect3DVertexBuffer9_GetPriority(ptr)
//= i32 IDirect3DVertexBuffer9_PreLoad(ptr)
//= i32 IDirect3DVertexBuffer9_GetType(ptr)
//= i32 IDirect3DVertexBuffer9_Lock(ptr, i32, i32, ptr, i32) = w_IDirect3DVertexBuffer9_Lock
//= i32 IDirect3DVertexBuffer9_Unlock(ptr) = w_IDirect3DVertexBuffer9_Unlock
//= i32 IDirect3DVertexBuffer9_GetDesc(ptr, ptr) = w_IDirect3DVertexBuffer9_GetDesc
//= i32 IDirect3DIndexBuffer9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DIndexBuffer9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DIndexBuffer9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DIndexBuffer9_GetDevice(ptr)
//= i32 IDirect3DIndexBuffer9_SetPrivateData(ptr)
//= i32 IDirect3DIndexBuffer9_GetPrivateData(ptr)
//= i32 IDirect3DIndexBuffer9_FreePrivateData(ptr)
//= i32 IDirect3DIndexBuffer9_SetPriority(ptr)
//= i32 IDirect3DIndexBuffer9_GetPriority(ptr)
//= i32 IDirect3DIndexBuffer9_PreLoad(ptr)
//= i32 IDirect3DIndexBuffer9_GetType(ptr)
//= i32 IDirect3DIndexBuffer9_Lock(ptr, i32, i32, ptr, i32) = w_IDirect3DVertexBuffer9_Lock
//= i32 IDirect3DIndexBuffer9_Unlock(ptr) = w_IDirect3DVertexBuffer9_Unlock
//= i32 IDirect3DIndexBuffer9_GetDesc(ptr, ptr) = w_IDirect3DIndexBuffer9_GetDesc
//= i32 IDirect3DTexture9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DTexture9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DTexture9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DTexture9_GetDevice(ptr)
//= i32 IDirect3DTexture9_SetPrivateData(ptr)
//= i32 IDirect3DTexture9_GetPrivateData(ptr)
//= i32 IDirect3DTexture9_FreePrivateData(ptr)
//= i32 IDirect3DTexture9_SetPriority(ptr)
//= i32 IDirect3DTexture9_GetPriority(ptr)
//= i32 IDirect3DTexture9_PreLoad(ptr)
//= i32 IDirect3DTexture9_GetType(ptr)
//= i32 IDirect3DTexture9_SetLOD(ptr)
//= i32 IDirect3DTexture9_GetLOD(ptr)
//= i32 IDirect3DTexture9_GetLevelCount(ptr) = w_IDirect3DTexture9_GetLevelCount
//= i32 IDirect3DTexture9_SetAutoGenFilterType(ptr)
//= i32 IDirect3DTexture9_GetAutoGenFilterType(ptr)
//= i32 IDirect3DTexture9_GenerateMipSubLevels(ptr)
//= i32 IDirect3DTexture9_GetLevelDesc(ptr, i32, ptr) = w_IDirect3DTexture9_GetLevelDesc
//= i32 IDirect3DTexture9_GetSurfaceLevel(ptr, i32, ptr) = w_IDirect3DTexture9_GetSurfaceLevel
//= i32 IDirect3DTexture9_LockRect(ptr, i32, ptr, ptr, i32) = w_IDirect3DTexture9_LockRect
//= i32 IDirect3DTexture9_UnlockRect(ptr, i32) = w_IDirect3DTexture9_UnlockRect
//= i32 IDirect3DTexture9_AddDirtyRect(ptr)
//= i32 IDirect3DSurface9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DSurface9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DSurface9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DSurface9_GetDevice(ptr)
//= i32 IDirect3DSurface9_SetPrivateData(ptr)
//= i32 IDirect3DSurface9_GetPrivateData(ptr)
//= i32 IDirect3DSurface9_FreePrivateData(ptr)
//= i32 IDirect3DSurface9_SetPriority(ptr)
//= i32 IDirect3DSurface9_GetPriority(ptr)
//= i32 IDirect3DSurface9_PreLoad(ptr)
//= i32 IDirect3DSurface9_GetType(ptr)
//= i32 IDirect3DSurface9_GetContainer(ptr)
//= i32 IDirect3DSurface9_GetDesc(ptr, ptr) = w_IDirect3DSurface9_GetDesc
//= i32 IDirect3DSurface9_LockRect(ptr, ptr, ptr, i32) = w_IDirect3DSurface9_LockRect
//= i32 IDirect3DSurface9_UnlockRect(ptr) = w_IDirect3DSurface9_UnlockRect
//= i32 IDirect3DSurface9_GetDC(ptr)
//= i32 IDirect3DSurface9_ReleaseDC(ptr)
//= i32 IDirect3DVertexDeclaration9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DVertexDeclaration9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DVertexDeclaration9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DVertexDeclaration9_GetDevice(ptr)
//= i32 IDirect3DVertexDeclaration9_GetDeclaration(ptr, ptr, ptr) = w_IDirect3DVertexDeclaration9_GetDeclaration
//= i32 IDirect3DVertexShader9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DVertexShader9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DVertexShader9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DVertexShader9_GetDevice(ptr)
//= i32 IDirect3DVertexShader9_GetFunction(ptr, ptr, ptr) = w_IDirect3DVertexShader9_GetFunction
//= i32 IDirect3DPixelShader9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DPixelShader9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DPixelShader9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DPixelShader9_GetDevice(ptr)
//= i32 IDirect3DPixelShader9_GetFunction(ptr, ptr, ptr) = w_IDirect3DPixelShader9_GetFunction

enum { FACTORY = 1, DEVICE, BUFFER, TEXTURE, SURFACE, DECLARATION, VSHADER, PSHADER };

// What every object begins with. The first member is the table.
struct object { void **table; int refs, type; };

typedef struct { float m[16]; } matrix;

struct buffer {
    struct object o;
    uint8_t *bytes;
    uint32_t length, fvf, format;
    bool changed;
    id<MTLBuffer> copy;
};

struct surface;
struct texture {
    struct object o;
    int width, height, levels;
    uint32_t format;
    uint8_t *bytes[16];
    bool changed;
    id<MTLTexture> gpu;
    struct surface *level[16];
};

// A level of a texture, memory of its own, or what is drawn to.
struct surface {
    struct object o;
    struct texture *texture;
    int level, width, height;
    uint32_t format;
    uint8_t *bytes;
    id<MTLTexture> target;
};

struct element { uint16_t stream, offset; uint8_t type, method, usage, index; };
struct declaration { struct object o; struct element elements[64]; int count; };

struct shader {
    struct object o;
    uint32_t *code;
    int words;
    id<MTLLibrary> library;
    id<MTLFunction> function;
    // Which inputs a vertex shader reads, by attribute number.
    uint32_t inputs;
    // For shaders that do not say what their registers hold: the attribute of
    // each, plus one.
    uint8_t declared[17];
    uint32_t samplers;
};

struct present {
    uint32_t width, height, format, count, samples, quality, swap;
    handle window;
    int32_t windowed, depth_stencil;
    uint32_t depth_format, flags, refresh, interval;
};

struct stream { struct buffer *buffer; uint32_t offset, stride; };

struct device {
    struct object o;
    struct object *factory;
    struct present present;
    handle window;
    id<MTLDevice> gpu;
    id<MTLCommandQueue> queue;
    id<MTLCommandBuffer> commands;
    id<MTLRenderCommandEncoder> pass;
    id<MTLTexture> depth;
    CAMetalLayer *layer;
    struct surface *back, *depth_surface;
    // What the next pass does to what is there.
    bool clear_color, clear_depth, clear_stencil;
    MTLClearColor color;
    float z;
    uint32_t stencil;

    uint32_t states[256];
    uint32_t stage[8][33];
    uint32_t sampler[16][14];
    matrix world, view, projection, texture_matrix[8];
    struct { uint32_t x, y, width, height; float near, far; } viewport;
    rect scissor;
    float material[17];
    // D3DLIGHT9 as it was given, and whether each is on.
    struct light { uint32_t type; float diffuse[4], specular[4], ambient[4], position[3], direction[3], range, falloff, attenuation[3], theta, phi; } lights[32];
    bool lit[32];
    struct texture *textures[16];
    struct stream streams[4];
    struct buffer *indices;
    uint32_t fvf;
    struct declaration *declaration;
    struct shader *vs, *ps;
    float vs_constants[256][4], ps_constants[224][4];
    NSMutableDictionary *pipelines, *depths, *samplers, *fixed;
};

static void **table_of(const char *interface, const char *const *names, int count) {
#ifdef BL32
    // Version 8 gives objects their tables itself.
    return NULL;
#endif
    void **t = calloc(count, sizeof *t);
    for (int i = 0; i < count; i++) {
        char name[128];
        snprintf(name, sizeof name, "%s_%s", interface, names[i]);
        t[i] = bl_function(name);
        if (!t[i]) fprintf(stderr, "d3d9: no entry for %s\n", name);
    }
    return t;
}
static void *object_new(size_t size, int type, void **table) {
    struct object *o = calloc(1, size);
    *o = (struct object){table, 1, type};
    return o;
}
static int missing(const char *name) {
    fprintf(stderr, "d3d9: %s is not implemented\n", name);
    return E_NOTIMPL;
}

int w_d3d9_Release(struct object *);
extern int w_GetClientRect(handle, rect *);
static struct surface *surface_new(int, int, uint32_t);
static bool compile(id<MTLDevice>, struct shader *, NSString *);

// ---- Buffers ---------------------------------------------------------------

int w_IDirect3DVertexBuffer9_Lock(struct buffer *b, uint32_t offset, uint32_t size, void **to, uint32_t flags) {
    if (offset > b->length) return INVALIDCALL;
    *to = b->bytes + offset;
    return 0;
}
int w_IDirect3DVertexBuffer9_Unlock(struct buffer *b) {
    b->changed = true;
    return 0;
}
int w_IDirect3DVertexBuffer9_GetDesc(struct buffer *b, uint32_t *to) {
    // Format, Type, Usage, Pool, Size, FVF
    memcpy(to, (uint32_t[]){100, 6, 0, 0, b->length, b->fvf}, 24);
    return 0;
}
int w_IDirect3DIndexBuffer9_GetDesc(struct buffer *b, uint32_t *to) {
    memcpy(to, (uint32_t[]){b->format, 7, 0, 0, b->length}, 20);
    return 0;
}

// ---- Formats ---------------------------------------------------------------

enum { A8R8G8B8 = 21, X8R8G8B8 = 22, R5G6B5 = 23, A8 = 28, L8 = 50, D24S8 = 75, D24X8 = 77, D16 = 80, INDEX16 = 101, INDEX32 = 102,
       R8G8B8 = 20, X1R5G5B5 = 24, A1R5G5B5 = 25, A4R4G4B4 = 26, DXT1 = 0x31545844, DXT3 = 0x33545844, DXT5 = 0x35545844 };

static bool blocks(uint32_t f) { return f == DXT1 || f == DXT3 || f == DXT5; }
// Bytes of a row (of blocks, if compressed) and the number of rows.
static int pitch_of(uint32_t f, int width) {
    if (blocks(f)) return (width + 3) / 4 * (f == DXT1 ? 8 : 16);
    return width * (f == A8 || f == L8 ? 1 : f == R5G6B5 || f == X1R5G5B5 || f == A1R5G5B5 || f == A4R4G4B4 ? 2 : f == R8G8B8 ? 3 : 4);
}
static int rows_of(uint32_t f, int height) { return blocks(f) ? (height + 3) / 4 : height; }
static bool known_format(uint32_t f) {
    return f == A8R8G8B8 || f == X8R8G8B8 || f == R5G6B5 || f == X1R5G5B5 || f == A1R5G5B5 || f == A4R4G4B4 || f == R8G8B8 || f == A8 || f == L8 || blocks(f);
}

// ---- Textures and surfaces -------------------------------------------------

static struct surface *surface_new(int width, int height, uint32_t format);

int w_IDirect3DTexture9_GetLevelCount(struct texture *t) { return t->levels; }
static void describe(uint32_t *to, uint32_t format, int width, int height) {
    // Format, Type, Usage, Pool, MultiSampleType, Quality, Width, Height
    memcpy(to, (uint32_t[]){format, 1, 0, 0, 0, 0, width, height}, 32);
}
static int level_size(int size, int level) { return size >> level ?: 1; }
int w_IDirect3DTexture9_GetLevelDesc(struct texture *t, uint32_t level, uint32_t *to) {
    if (level >= t->levels) return INVALIDCALL;
    describe(to, t->format, level_size(t->width, level), level_size(t->height, level));
    return 0;
}
struct locked { int pitch; void *bits; };
static void lock(uint8_t *bytes, uint32_t format, int width, struct locked *to, const rect *part) {
    to->pitch = pitch_of(format, width);
    int x = part ? part->left : 0, y = part ? part->top : 0;
    to->bits = bytes + rows_of(format, y) * to->pitch + pitch_of(format, x);
}
int w_IDirect3DTexture9_LockRect(struct texture *t, uint32_t level, struct locked *to, const rect *part, uint32_t flags) {
    if (level >= t->levels) return INVALIDCALL;
    lock(t->bytes[level], t->format, level_size(t->width, level), to, part);
    return 0;
}
int w_IDirect3DTexture9_UnlockRect(struct texture *t, uint32_t level) {
    t->changed = true;
    return 0;
}
int w_IDirect3DTexture9_GetSurfaceLevel(struct texture *t, uint32_t level, struct surface **to) {
    if (level >= t->levels) return INVALIDCALL;
    if (!t->level[level]) {
        struct surface *s = surface_new(level_size(t->width, level), level_size(t->height, level), t->format);
        s->texture = t, s->level = level;
        t->level[level] = s;
    }
    t->level[level]->o.refs++;
    *to = t->level[level];
    return 0;
}
int w_IDirect3DSurface9_GetDesc(struct surface *s, uint32_t *to) {
    describe(to, s->format, s->width, s->height);
    return 0;
}
int w_IDirect3DSurface9_LockRect(struct surface *s, struct locked *to, const rect *part, uint32_t flags) {
    uint8_t *bytes = s->texture ? s->texture->bytes[s->level] : s->bytes;
    if (!bytes) return INVALIDCALL;
    lock(bytes, s->format, s->width, to, part);
    return 0;
}
int w_IDirect3DSurface9_UnlockRect(struct surface *s) {
    if (s->texture) s->texture->changed = true;
    return 0;
}

// What the GPU samples, brought up to date.
static id<MTLTexture> upload(struct device *d, struct texture *t) {
    if (t->gpu && !t->changed) return t->gpu;
    // A new one: what is already drawn keeps the old.
    [t->gpu release];
    MTLPixelFormat f = t->format == A8 ? MTLPixelFormatA8Unorm : t->format == L8 ? MTLPixelFormatR8Unorm
        : t->format == DXT1 ? MTLPixelFormatBC1_RGBA : t->format == DXT3 ? MTLPixelFormatBC2_RGBA
        : t->format == DXT5 ? MTLPixelFormatBC3_RGBA : MTLPixelFormatBGRA8Unorm;
    MTLTextureDescriptor *desc = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:f width:t->width height:t->height mipmapped:NO];
    desc.mipmapLevelCount = t->levels;
    if (t->format == L8)
        desc.swizzle = MTLTextureSwizzleChannelsMake(MTLTextureSwizzleRed, MTLTextureSwizzleRed, MTLTextureSwizzleRed, MTLTextureSwizzleOne);
    t->gpu = [d->gpu newTextureWithDescriptor:desc];
    for (int l = 0; l < t->levels; l++) {
        int w = level_size(t->width, l), h = level_size(t->height, l), pitch = pitch_of(t->format, w);
        const uint8_t *from = t->bytes[l];
        uint32_t *converted = NULL;
        if (t->format == R5G6B5 || t->format == X8R8G8B8 || t->format == X1R5G5B5 || t->format == A1R5G5B5 || t->format == A4R4G4B4 || t->format == R8G8B8) {
            converted = malloc((size_t)w * h * 4);
            for (int i = 0; i < w * h; i++) {
                if (t->format == X8R8G8B8) converted[i] = ((const uint32_t *)from)[i] | 0xff000000;
                else if (t->format == R8G8B8) {
                    const uint8_t *p = from + 3 * i;
                    converted[i] = 0xff000000 | p[2] << 16 | p[1] << 8 | p[0];
                } else if (t->format == A4R4G4B4) {
                    uint32_t p = ((const uint16_t *)from)[i];
                    converted[i] = (p >> 12) * 0x11u << 24 | (p >> 8 & 15) * 0x11u << 16 | (p >> 4 & 15) * 0x11u << 8 | (p & 15) * 0x11u;
                } else if (t->format != R5G6B5) {
                    uint32_t p = ((const uint16_t *)from)[i], r = p >> 10 & 31, g = p >> 5 & 31, b = p & 31;
                    converted[i] = (t->format == X1R5G5B5 || p >> 15 ? 0xff000000 : 0) | (r * 255 / 31) << 16 | (g * 255 / 31) << 8 | b * 255 / 31;
                } else {
                    uint32_t p = ((const uint16_t *)from)[i], r = p >> 11, g = p >> 5 & 63, b = p & 31;
                    converted[i] = 0xff000000 | (r * 255 / 31) << 16 | (g * 255 / 63) << 8 | b * 255 / 31;
                }
            }
            from = (const uint8_t *)converted, pitch = w * 4;
        }
        [t->gpu replaceRegion:MTLRegionMake2D(0, 0, w, h) mipmapLevel:l withBytes:from bytesPerRow:pitch];
        free(converted);
    }
    t->changed = false;
    return t->gpu;
}

// ---- Declarations and shaders -----------------------------------------------

int w_IDirect3DVertexDeclaration9_GetDeclaration(struct declaration *v, struct element *to, uint32_t *count) {
    if (to) {
        memcpy(to, v->elements, v->count * sizeof *to);
        to[v->count] = (struct element){0xff, 0, 17};
    }
    *count = v->count + 1;
    return 0;
}
static int get_function(struct shader *s, void *to, uint32_t *size) {
    if (to) memcpy(to, s->code, s->words * 4);
    *size = s->words * 4;
    return 0;
}
int w_IDirect3DVertexShader9_GetFunction(struct shader *s, void *to, uint32_t *size) { return get_function(s, to, size); }
int w_IDirect3DPixelShader9_GetFunction(struct shader *s, void *to, uint32_t *size) { return get_function(s, to, size); }

// ---- Shaders, as Metal source ----------------------------------------------

// What passes from the vertex stage to the fragment stage, whoever wrote them.
#define VARYINGS \
    "struct V { float4 position [[position]]; float4 color0; float4 color1;\n" \
    " float4 t0; float4 t1; float4 t2; float4 t3; float4 t4; float4 t5; float4 t6; float4 t7; float fog; float size [[point_size]]; };\n" \
    "struct F { float4 position [[position]]; float4 color0; float4 color1;\n" \
    " float4 t0; float4 t1; float4 t2; float4 t3; float4 t4; float4 t5; float4 t6; float4 t7; float fog; };\n"

// The attribute that holds what has a Direct3D usage, or -1.
static int attribute_of(int usage, int index) {
    switch (usage) {
    case 0: case 9: return index ? -1 : 0;           // position, transformed or not
    case 3: return index ? -1 : 1;                   // normal
    case 10: return index < 2 ? 2 + index : -1;      // colour
    case 5: return index < 8 ? 4 + index : -1;       // texture coordinates
    case 1: return index ? -1 : 12;                  // blend weight
    case 2: return index ? -1 : 13;                  // blend indices
    case 6: return index ? -1 : 14;                  // tangent
    case 7: return index ? -1 : 15;                  // binormal
    case 4: return index ? -1 : 16;                  // point size
    default: return -1;
    }
}
// The varying for a usage that a vertex shader writes or a pixel shader reads.
static NSString *varying_of(int usage, int index) {
    if (usage == 0 || usage == 9) return @"position";
    if (usage == 10) return index ? @"color1" : @"color0";
    if (usage == 5) return [NSString stringWithFormat:@"t%d", index & 7];
    if (usage == 11) return @"fog";
    if (usage == 4) return @"size";
    return nil;
}

struct translation {
    bool pixel, failed;
    int major;
    NSMutableString *body, *locals;
    // Named by `dcl`: input and output registers.
    NSString *inputs[32], *outputs[32];
    uint32_t used_inputs, samplers;
    bool defined[256];
};

static int register_type(uint32_t t) { return (t >> 28 & 7) | (t >> 8 & 0x18); }

static NSString *source(struct translation *x, uint32_t t, uint32_t relative) {
    int type = register_type(t), n = t & 0x7ff;
    NSString *r = nil;
    switch (type) {
    case 0: r = [NSString stringWithFormat:@"r%d", n]; break;
    case 1:
        if (x->pixel && x->major < 3) r = n ? @"in.color1" : @"in.color0";
        else r = x->inputs[n & 31];
        break;
    case 2:
        if (t & 0x2000) {
            int c = relative >> 16 & 3;
            r = [NSString stringWithFormat:@"c[clamp(%d + a0.%c, 0, %d)]", n, "xyzw"[x->major < 2 ? 0 : c], x->pixel ? 223 : 255];
        } else if (x->defined[n & 255]) r = [NSString stringWithFormat:@"k%d", n];
        else r = [NSString stringWithFormat:@"c[%d]", n];
        break;
    case 3: r = x->pixel ? [NSString stringWithFormat:@"in.t%d", n & 7] : @"float4(a0)"; break;
    default: break;
    }
    if (!r) {
        x->failed = true;
        ONCE("a shader reads a register of type %d\n", type);
        return @"float4(0)";
    }
    int swizzle = t >> 16 & 0xff;
    if (swizzle != 0xe4) {
        char s[5] = {0};
        for (int i = 0; i < 4; i++) s[i] = "xyzw"[swizzle >> 2 * i & 3];
        r = [NSString stringWithFormat:@"%@.%s", r, s];
    }
    switch (t >> 24 & 15) {
    case 0: return r;
    case 1: return [NSString stringWithFormat:@"(-%@)", r];
    case 11: return [NSString stringWithFormat:@"abs(%@)", r];
    case 12: return [NSString stringWithFormat:@"(-abs(%@))", r];
    default:
        x->failed = true;
        ONCE("a shader uses source modifier %d\n", t >> 24 & 15);
        return r;
    }
}

static NSString *destination(struct translation *x, uint32_t t) {
    int type = register_type(t), n = t & 0x7ff;
    switch (type) {
    case 0: return [NSString stringWithFormat:@"r%d", n];
    case 3: return x->pixel ? [NSString stringWithFormat:@"r%d", 32 + (n & 7)] : @"a0f";
    case 4: return n == 0 ? @"out.position" : n == 1 ? @"fogv" : @"sizev";
    case 5: return n ? @"out.color1" : @"out.color0";
    case 6:
        if (x->major >= 3) return x->outputs[n & 31] ?: @"trash";
        return [NSString stringWithFormat:@"out.t%d", n & 7];
    case 8: if (n == 0) return @"oC0"; break;
    }
    x->failed = true;
    ONCE("a shader writes a register of type %d\n", type);
    return @"trash";
}

static void assign(struct translation *x, uint32_t dest, NSString *value) {
    NSString *d = destination(x, dest);
    if ([d isEqualToString:@"fogv"] || [d isEqualToString:@"sizev"]) d = @"trash";
    char mask[5] = {0};
    int n = 0;
    for (int i = 0; i < 4; i++)
        if (dest >> (16 + i) & 1) mask[n++] = "xyzw"[i];
    if (dest >> 20 & 1) value = [NSString stringWithFormat:@"saturate(%@)", value];
    // Scalars go to every lane of the mask.
    [x->body appendFormat:@"  { float4 v = float4(%@); %@.%s = v.%s; }\n", value, d, mask, mask];
}

// The body of a function for this code, or nil for what cannot be translated.
static NSString *translate(struct shader *s, bool pixel) {
    const uint32_t *p = s->code, *end = s->code + s->words;
    struct translation x = {.pixel = pixel, .major = p[0] >> 8 & 0xff};
    x.body = [NSMutableString string], x.locals = [NSMutableString string];
    if (x.major < 2 && !(!pixel && x.major == 1)) {
        ONCE("shader model %d.%d is not supported\n", x.major, p[0] & 0xff);
        return nil;
    }
    for (int i = 0; i < 17; i++)
        if (s->declared[i]) {
            x.inputs[i] = [NSString stringWithFormat:@"vin.a%d", s->declared[i] - 1];
            x.used_inputs |= 1u << (s->declared[i] - 1);
        }
    for (p++; p < end && *p != 0xffff;) {
        uint32_t head = *p++, op = head & 0xffff;
        if (op == 0xfffe) {
            p += head >> 16 & 0x7fff;
            continue;
        }
        // Model 1 does not say how long instructions are.
        int length = head >> 24 & 15;
        if (x.major < 2) {
            if (op == 31) length = 2;
            else if (op == 81) length = 5;
            else
                for (length = 0; p + length < end && p[length] & 0x80000000;) length++;
        }
        const uint32_t *a = p;
        p += length;
        if (op == 31) {   // dcl
            uint32_t usage = a[0], reg = a[1];
            int type = register_type(reg), n = reg & 0x7ff;
            if (type == 10) x.samplers |= 1u << (n & 15);
            else if (!pixel && type == 1) {
                int at = attribute_of(usage & 31, usage >> 16 & 15);
                if (at < 0) {
                    ONCE("a vertex shader reads usage %d\n", usage & 31);
                    return nil;
                }
                x.used_inputs |= 1u << at;
                x.inputs[n & 31] = [NSString stringWithFormat:@"vin.a%d", at];
            } else if (x.major >= 3) {
                NSString *name = varying_of(usage & 31, usage >> 16 & 15);
                if (!name) continue;
                if (pixel) x.inputs[n & 31] = [@"in." stringByAppendingString:name];
                else x.outputs[n & 31] = [name isEqualToString:@"fog"] || [name isEqualToString:@"size"] ? nil : [@"out." stringByAppendingString:name];
            }
            continue;
        }
        if (op == 81) {   // def
            int n = a[0] & 0x7ff;
            x.defined[n & 255] = true;
            [x.locals appendFormat:@"  const float4 k%d = as_type<float4>(uint4(%uu, %uu, %uu, %uu));\n", n, a[1], a[2], a[3], a[4]];
            continue;
        }
        if (op == 0) continue;
        if (op == 65) {   // texkill
            [x.body appendFormat:@"  if (any(%@.xyz < 0)) discard_fragment();\n", destination(&x, a[0])];
            continue;
        }
        NSString *s1 = @"", *s2 = @"", *s3 = @"";
        const uint32_t *q = a + 1;
        NSString *src[3];
        int sources = 0;
        while (q < p && sources < 3) {
            uint32_t t = *q++, relative = 0;
            if (t & 0x2000 && x.major >= 2) relative = *q++;
            if (op == 66 && sources == 1) {
                src[sources++] = [NSString stringWithFormat:@"%d", t & 0x7ff];
                continue;
            }
            src[sources++] = source(&x, t, relative);
        }
        if (sources > 0) s1 = src[0];
        if (sources > 1) s2 = src[1];
        if (sources > 2) s3 = src[2];
        NSString *v = nil;
        switch (op) {
        case 1: case 46: v = s1; break;
        case 2: v = [NSString stringWithFormat:@"%@ + %@", s1, s2]; break;
        case 3: v = [NSString stringWithFormat:@"%@ - %@", s1, s2]; break;
        case 4: v = [NSString stringWithFormat:@"%@ * %@ + %@", s1, s2, s3]; break;
        case 5: v = [NSString stringWithFormat:@"%@ * %@", s1, s2]; break;
        case 6: v = [NSString stringWithFormat:@"(%@.x == 0.0 ? 3.4e38 : 1.0 / %@.x)", s1, s1]; break;
        case 7: v = [NSString stringWithFormat:@"rsqrt(abs(%@.x))", s1]; break;
        case 8: v = [NSString stringWithFormat:@"dot(%@.xyz, %@.xyz)", s1, s2]; break;
        case 9: v = [NSString stringWithFormat:@"dot(%@, %@)", s1, s2]; break;
        case 10: v = [NSString stringWithFormat:@"min(%@, %@)", s1, s2]; break;
        case 11: v = [NSString stringWithFormat:@"max(%@, %@)", s1, s2]; break;
        case 12: v = [NSString stringWithFormat:@"float4(%@ < %@)", s1, s2]; break;
        case 13: v = [NSString stringWithFormat:@"float4(%@ >= %@)", s1, s2]; break;
        case 14: v = [NSString stringWithFormat:@"exp2(%@.x)", s1]; break;
        case 15: v = [NSString stringWithFormat:@"log2(abs(%@.x))", s1]; break;
        case 18: v = [NSString stringWithFormat:@"mix(%@, %@, %@)", s3, s2, s1]; break;
        case 19: v = [NSString stringWithFormat:@"fract(%@)", s1]; break;
        case 32: v = [NSString stringWithFormat:@"pow(abs(%@.x), %@.x)", s1, s2]; break;
        case 33: v = [NSString stringWithFormat:@"float4(cross(%@.xyz, %@.xyz), 1)", s1, s2]; break;
        case 35: v = [NSString stringWithFormat:@"abs(%@)", s1]; break;
        case 36: v = [NSString stringWithFormat:@"%@ * rsqrt(dot(%@.xyz, %@.xyz))", s1, s1, s1]; break;
        case 37: v = [NSString stringWithFormat:@"float4(cos(%@.x), sin(%@.x), 0, 0)", s1, s1]; break;
        case 16:   // lit
            v = [NSString stringWithFormat:@"float4(1, max(%@.x, 0.0), %@.x > 0 ? pow(max(%@.y, 0.0), clamp(%@.w, -128.0, 128.0)) : 0.0, 1)", s1, s1, s1, s1];
            break;
        case 17: v = [NSString stringWithFormat:@"float4(1, %@.y * %@.y, %@.z, %@.w)", s1, s2, s1, s2]; break;
        case 78: v = [NSString stringWithFormat:@"float4(exp2(floor(%@.w)), fract(%@.w), exp2(%@.w), 1)", s1, s1, s1]; break;
        case 79: v = [NSString stringWithFormat:@"log2(abs(%@.w))", s1]; break;
        case 88: v = [NSString stringWithFormat:@"select(%@, %@, %@ >= 0)", s3, s2, s1]; break;
        case 90: v = [NSString stringWithFormat:@"dot(%@.xy, %@.xy) + %@.x", s1, s2, s3]; break;
        case 66: {   // texld: the second source is the sampler
            int n = src[1].intValue & 15;
            v = [NSString stringWithFormat:@"tex%d.sample(smp%d, %@.xy)", n, n, s1];
            break;
        }
        case 20: case 21: case 22: case 23: case 24: {
            // Rows of a matrix in consecutive constants.
            int rows = op == 20 ? 4 : op == 22 || op == 23 ? (op == 22 ? 4 : 3) : op == 21 ? 3 : 2;
            int wide = op == 20 || op == 21;
            int base = (a[2] & 0x7ff);
            NSMutableArray *parts = [NSMutableArray array];
            for (int i = 0; i < 4; i++)
                [parts addObject:i < rows ? [NSString stringWithFormat:wide ? @"dot(%@, c[%d])" : @"dot(%@.xyz, c[%d].xyz)", s1, base + i] : @"0"];
            v = [NSString stringWithFormat:@"float4(%@)", [parts componentsJoinedByString:@", "]];
            break;
        }
        default:
            ONCE("a shader uses instruction %u\n", op);
            return nil;
        }
        if (op == 46 && register_type(a[0]) == 3) {
            [x.body appendFormat:@"  a0 = int4(rint(float4(%@)));\n", v];
            continue;
        }
        assign(&x, a[0], v);
        if (!pixel && register_type(a[0]) == 3) [x.body appendString:@"  a0 = int4(rint(a0f));\n"];
    }
    if (x.failed) return nil;
    s->inputs = x.used_inputs, s->samplers = x.samplers;

    NSMutableString *out = [NSMutableString stringWithString:@"#include <metal_stdlib>\nusing namespace metal;\n" VARYINGS];
    if (!pixel) {
        [out appendString:@"struct In {\n"];
        for (int i = 0; i <= 16; i++)
            if (x.used_inputs >> i & 1) [out appendFormat:@"  float4 a%d [[attribute(%d)]];\n", i, i];
        [out appendString:@"};\nvertex V shade(In vin [[stage_in]], constant float4 *c [[buffer(10)]], constant float2 &half_pixel [[buffer(11)]]) {\n"
                           "  V out = {}; out.color0 = float4(1); out.size = 1; float4 trash = 0; float4 a0f = 0; int4 a0 = 0;\n"];
    } else {
        [out appendString:@"fragment float4 shade(F in [[stage_in]], constant float4 *c [[buffer(10)]], constant float4 &alpha [[buffer(11)]]"];
        for (int i = 0; i < 16; i++)
            if (x.samplers >> i & 1) [out appendFormat:@", texture2d<float> tex%d [[texture(%d)]], sampler smp%d [[sampler(%d)]]", i, i, i, i];
        [out appendString:@") {\n  float4 oC0 = 0; float4 trash = 0; int4 a0 = 0;\n"];
    }
    for (int i = 0; i < 40; i++) [out appendFormat:@"  float4 r%d = 0;\n", i];
    [out appendString:x.locals];
    [out appendString:x.body];
    [out appendString:pixel ? @"  if (!alpha_passes(oC0.a, alpha)) discard_fragment();\n  return oC0;\n}\n"
                            : @"  out.position.x -= half_pixel.x * out.position.w;\n  out.position.y += half_pixel.y * out.position.w;\n  return out;\n}\n"];
    if (pixel)
        [out replaceOccurrencesOfString:@"fragment float4 shade" withString:
            @"static bool alpha_passes(float a, float4 t) {\n  int f = int(t.y); float v = rint(a * 255), r = t.x;\n"
             "  return f == 8 || (f == 2 && v < r) || (f == 3 && v == r) || (f == 4 && v <= r) || (f == 5 && v > r) || (f == 6 && v != r) || (f == 7 && v >= r);\n}\nfragment float4 shade"
            options:0 range:NSMakeRange(0, out.length)];
    return out;
}

static bool compile(id<MTLDevice> gpu, struct shader *s, NSString *text) {
    NSError *error = nil;
    s->library = [gpu newLibraryWithSource:text options:nil error:&error];
    if (!s->library) {
        fprintf(stderr, "d3d9: Metal does not accept a translated shader: %s\n%s\n", error.localizedDescription.UTF8String, text.UTF8String);
        return false;
    }
    s->function = [s->library newFunctionWithName:@"shade"];
    return true;
}

static int create_shader(struct device *d, const uint32_t *code, struct shader **to, bool pixel, const uint8_t *declared) {
    if (!code || code[0] >> 16 != (pixel ? 0xffff : 0xfffe)) return INVALIDCALL;
    int words = 1;
    while (code[words] != 0xffff && words < 65536) {
        if ((code[words] & 0xffff) == 0xfffe) words += code[words] >> 16 & 0x7fff;
        words++;
    }
    static void **tables[2];
    static const char *const names[] = {"QueryInterface", "AddRef", "Release", "GetDevice", "GetFunction"};
    if (!tables[pixel]) tables[pixel] = table_of(pixel ? "IDirect3DPixelShader9" : "IDirect3DVertexShader9", names, 5);
    struct shader *s = object_new(sizeof *s, pixel ? PSHADER : VSHADER, tables[pixel]);
    s->words = words + 1;
    if (declared) memcpy(s->declared, declared, sizeof s->declared);
    s->code = memcpy(malloc(s->words * 4), code, s->words * 4);
    @autoreleasepool {
        NSString *text = translate(s, pixel);
        if (!text || !compile(d->gpu, s, text)) {
            free(s->code);
            free(s);
            return INVALIDCALL;
        }
    }
    *to = s;
    return 0;
}

// ---- Surfaces and buffers of a device ----------------------------------------

static struct surface *surface_new(int width, int height, uint32_t format) {
    static void **table;
    static const char *const names[] = {"QueryInterface", "AddRef", "Release", "GetDevice", "SetPrivateData", "GetPrivateData",
        "FreePrivateData", "SetPriority", "GetPriority", "PreLoad", "GetType", "GetContainer", "GetDesc", "LockRect", "UnlockRect",
        "GetDC", "ReleaseDC"};
    if (!table) table = table_of("IDirect3DSurface9", names, 17);
    struct surface *s = object_new(sizeof *s, SURFACE, table);
    s->width = width, s->height = height, s->format = format;
    return s;
}

static struct buffer *buffer_new(const char *interface, uint32_t length) {
    static void **tables[2];
    static const char *const names[] = {"QueryInterface", "AddRef", "Release", "GetDevice", "SetPrivateData", "GetPrivateData",
        "FreePrivateData", "SetPriority", "GetPriority", "PreLoad", "GetType", "Lock", "Unlock", "GetDesc"};
    bool index = strstr(interface, "Index") != NULL;
    if (!tables[index]) tables[index] = table_of(interface, names, 14);
    struct buffer *b = object_new(sizeof *b, BUFFER, tables[index]);
    b->length = length, b->bytes = calloc(length ?: 1, 1), b->changed = true;
    return b;
}

// ---- Reference counts -------------------------------------------------------

int w_d3d9_AddRef(struct object *o) { return ++o->refs; }
int w_d3d9_Release(struct object *o) {
    if (!o) return 0;
    int left = --o->refs;
    if (left > 0) return left;
    switch (o->type) {
    case BUFFER: {
        struct buffer *b = (struct buffer *)o;
        [b->copy release];
        free(b->bytes);
        break;
    }
    case TEXTURE: {
        struct texture *t = (struct texture *)o;
        [t->gpu release];
        for (int l = 0; l < t->levels; l++) {
            free(t->bytes[l]);
            if (t->level[l]) t->level[l]->texture = NULL;
        }
        break;
    }
    case SURFACE: {
        struct surface *s = (struct surface *)o;
        [s->target release];
        free(s->bytes);
        if (s->texture) s->texture->level[s->level] = NULL;
        break;
    }
    case VSHADER: case PSHADER: {
        // Pipelines made from it stay; it is only its code that goes.
        struct shader *s = (struct shader *)o;
        [s->function release];
        [s->library release];
        free(s->code);
        break;
    }
    case DEVICE: {
        struct device *d = (struct device *)o;
        [d->pipelines release];
        [d->depths release];
        [d->samplers release];
        [d->fixed release];
        [d->depth release];
        [d->queue release];
        [d->gpu release];
        break;
    }
    }
    free(o);
    return 0;
}
int w_d3d9_QueryInterface(struct object *o, const void *iid, struct object **to) {
    // IUnknown, and whatever the object already is.
    o->refs++;
    *to = o;
    return 0;
}

// What a device holds stays while it is set.
static void hold(struct object **slot, struct object *o) {
    if (o) o->refs++;
    if (*slot) w_d3d9_Release(*slot);
    *slot = o;
}
#define HOLD(slot, o) hold((struct object **)&(slot), (struct object *)(o))
static void give(void *to, void *object) {
    if (object) ((struct object *)object)->refs++;
    *(void **)to = object;
}

// ---- The factory -------------------------------------------------------------

static void **device_table(void);

void *w_Direct3DCreate9(uint32_t version) {
    static void **table;
    static const char *const names[] = {"QueryInterface", "AddRef", "Release", "RegisterSoftwareDevice", "GetAdapterCount",
        "GetAdapterIdentifier", "GetAdapterModeCount", "EnumAdapterModes", "GetAdapterDisplayMode", "CheckDeviceType",
        "CheckDeviceFormat", "CheckDeviceMultiSampleType", "CheckDepthStencilMatch", "CheckDeviceFormatConversion", "GetDeviceCaps",
        "GetAdapterMonitor", "CreateDevice"};
    if (!table) table = table_of("IDirect3D9", names, 17);
    return object_new(sizeof(struct object), FACTORY, table);
}

static void mode(uint32_t *to) {
    // Width, Height, RefreshRate, Format
    NSScreen *screen = NSScreen.mainScreen;
    double k = screen.backingScaleFactor ?: 1;
    to[0] = screen.frame.size.width * k ?: 1920, to[1] = screen.frame.size.height * k ?: 1080, to[2] = 60, to[3] = X8R8G8B8;
}
int w_IDirect3D9_GetAdapterCount(struct object *f) { return 1; }
int w_IDirect3D9_GetAdapterModeCount(struct object *f, uint32_t adapter, uint32_t format) { return format == X8R8G8B8 ? 1 : 0; }
int w_IDirect3D9_EnumAdapterModes(struct object *f, uint32_t adapter, uint32_t format, uint32_t n, uint32_t *to) {
    if (n || format != X8R8G8B8) return INVALIDCALL;
    mode(to);
    return 0;
}
int w_IDirect3D9_GetAdapterDisplayMode(struct object *f, uint32_t adapter, uint32_t *to) {
    mode(to);
    return 0;
}
int w_IDirect3D9_GetAdapterIdentifier(struct object *f, uint32_t adapter, uint32_t flags, char *to) {
    memset(to, 0, 1100);
    strcpy(to, "d3d9.dll");
    @autoreleasepool {
        id<MTLDevice> gpu = MTLCreateSystemDefaultDevice();
        snprintf(to + 512, 512, "%s", gpu.name.UTF8String);
        [gpu release];
    }
    strcpy(to + 1024, "\\\\.\\DISPLAY1");
    return 0;
}
int w_IDirect3D9_CheckDeviceType(struct object *f, uint32_t a, uint32_t type, uint32_t display, uint32_t back, int windowed) { return 0; }
int w_IDirect3D9_CheckDeviceFormat(struct object *f, uint32_t a, uint32_t type, uint32_t adapter, uint32_t usage, uint32_t resource, uint32_t format) {
    bool depth = format == D24S8 || format == D24X8 || format == D16;
    if (usage & 2) return depth ? 0 : NOTAVAILABLE;   // D3DUSAGE_DEPTHSTENCIL
    if (usage & 1) return NOTAVAILABLE;               // drawing to textures is not written
    return known_format(format) ? 0 : NOTAVAILABLE;
}
int w_IDirect3D9_CheckDeviceMultiSampleType(struct object *f, uint32_t a, uint32_t type, uint32_t format, int windowed, uint32_t samples, uint32_t *levels) {
    if (levels) *levels = 1;
    return samples ? NOTAVAILABLE : 0;
}
int w_IDirect3D9_CheckDepthStencilMatch(struct object *f, uint32_t a, uint32_t type, uint32_t adapter, uint32_t target, uint32_t depth) { return 0; }
int w_IDirect3D9_CheckDeviceFormatConversion(struct object *f, uint32_t a, uint32_t type, uint32_t from, uint32_t to) { return 0; }

static void capabilities(uint32_t *c) {
    memset(c, 0, 304);
    c[0] = 1;                      // hardware
    c[5] = 0x8000000f;             // presentation intervals
    c[7] = 0x0019aff0;             // device: T&L, pure, textures from video memory
    c[8] = 0x002fcef2;             // primitive: culling, masks, blend operations
    c[9] = 0x07732191;             // raster
    c[10] = c[13] = 0xff;          // comparisons
    c[11] = c[12] = 0x3fff;        // blend factors
    c[15] = 0x0001e85f;            // textures
    c[16] = 0x03030700;            // filters
    c[19] = 0x3f;                  // addressing
    c[22] = c[23] = 16384;         // texture size
    c[25] = 8192, c[26] = 8192, c[27] = 16;
    c[35] = 0x001fffff;            // vertex formats
    c[36] = 0x03ffffff;            // texture operations
    c[37] = 8, c[38] = 8;
    c[40] = 8, c[41] = 6;
    ((float *)c)[44] = 64;         // point size
    c[45] = 0x555555, c[46] = 0xffffff, c[47] = 4, c[48] = 508;
    c[49] = 0xfffe0300, c[50] = 256, c[51] = 0xffff0300;
    c[59] = 1;                     // simultaneous render targets
}
int w_IDirect3D9_GetDeviceCaps(struct object *f, uint32_t a, uint32_t type, uint32_t *to) {
    capabilities(to);
    return 0;
}
uint64_t w_IDirect3D9_GetAdapterMonitor(struct object *f, uint32_t a) { return 1; }

// The back and depth buffers, as the presentation asks for them.
static int make_buffers(struct device *d, struct present *p) {
    rect client;
    w_GetClientRect(p->window ?: d->window, &client);
    if (!p->width) p->width = client.right ?: 1;
    if (!p->height) p->height = client.bottom ?: 1;
    if (!p->format) p->format = X8R8G8B8;
    d->present = *p;
    MTLTextureDescriptor *desc = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatBGRA8Unorm
        width:p->width height:p->height mipmapped:NO];
    desc.usage = MTLTextureUsageRenderTarget | MTLTextureUsageShaderRead;
    desc.storageMode = MTLStorageModePrivate;
    struct surface *back = surface_new(p->width, p->height, p->format);
    back->target = [d->gpu newTextureWithDescriptor:desc];
    desc.pixelFormat = MTLPixelFormatDepth32Float_Stencil8;
    [d->depth release];
    d->depth = [d->gpu newTextureWithDescriptor:desc];
    if (d->back) w_d3d9_Release(&d->back->o);
    if (d->depth_surface) w_d3d9_Release(&d->depth_surface->o);
    d->back = back;
    d->depth_surface = surface_new(p->width, p->height, p->depth_format ?: D24S8);
    d->clear_color = d->clear_depth = d->clear_stencil = true;
    d->color = MTLClearColorMake(0, 0, 0, 1), d->z = 1;
    d->viewport = (typeof(d->viewport)){0, 0, p->width, p->height, 0, 1};
    d->scissor = (rect){0, 0, p->width, p->height};
    return 0;
}

static void identity(matrix *m) {
    *m = (matrix){{1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1}};
}
static void defaults(struct device *d) {
    memset(d->states, 0, sizeof d->states);
    memset(d->stage, 0, sizeof d->stage);
    memset(d->sampler, 0, sizeof d->sampler);
    memset(d->lit, 0, sizeof d->lit);
    d->states[7] = d->present.depth_stencil != 0;
    d->states[8] = 3, d->states[14] = 1, d->states[19] = 2, d->states[20] = 1, d->states[22] = 3, d->states[23] = 4;
    d->states[25] = 8, d->states[60] = 0xffffffff, d->states[137] = 1, d->states[141] = 1, d->states[145] = 1, d->states[146] = 2, d->states[168] = 15, d->states[171] = 1;
    for (int i = 0; i < 8; i++) {
        uint32_t *t = d->stage[i];
        t[1] = i ? 1 : 4, t[2] = 2, t[3] = 1, t[4] = i ? 1 : 2, t[5] = 2, t[6] = 1, t[11] = i, t[26] = t[27] = t[28] = 1;
        identity(&d->texture_matrix[i]);
    }
    for (int i = 0; i < 16; i++) d->sampler[i][1] = d->sampler[i][2] = d->sampler[i][3] = 1, d->sampler[i][5] = d->sampler[i][6] = 1;
    identity(&d->world), identity(&d->view), identity(&d->projection);
}

int w_IDirect3D9_CreateDevice(struct object *f, uint32_t adapter, uint32_t type, handle focus, uint32_t flags, struct present *p, struct device **to) {
    struct device *d = object_new(sizeof *d, DEVICE, device_table());
    @autoreleasepool {
        d->gpu = MTLCreateSystemDefaultDevice();
        if (!d->gpu) {
            free(d);
            return NOTAVAILABLE;
        }
        d->queue = [d->gpu newCommandQueue];
        d->pipelines = [NSMutableDictionary new], d->depths = [NSMutableDictionary new];
        d->samplers = [NSMutableDictionary new], d->fixed = [NSMutableDictionary new];
        d->factory = f, d->window = p->window ?: focus;
        make_buffers(d, p);
        defaults(d);
    }
    *to = d;
    return 0;
}

// ---- Passes ------------------------------------------------------------------

static void end_pass(struct device *d) {
    if (!d->pass) return;
    [d->pass endEncoding];
    [d->pass release];
    d->pass = nil;
}
static id<MTLRenderCommandEncoder> pass(struct device *d) {
    if (d->pass) return d->pass;
    if (!d->commands) d->commands = [[d->queue commandBuffer] retain];
    MTLRenderPassDescriptor *r = [MTLRenderPassDescriptor renderPassDescriptor];
    r.colorAttachments[0].texture = d->back->target;
    r.colorAttachments[0].loadAction = d->clear_color ? MTLLoadActionClear : MTLLoadActionLoad;
    r.colorAttachments[0].clearColor = d->color;
    r.colorAttachments[0].storeAction = MTLStoreActionStore;
    r.depthAttachment.texture = d->depth;
    r.depthAttachment.loadAction = d->clear_depth ? MTLLoadActionClear : MTLLoadActionLoad;
    r.depthAttachment.clearDepth = d->z;
    r.depthAttachment.storeAction = MTLStoreActionStore;
    r.stencilAttachment.texture = d->depth;
    r.stencilAttachment.loadAction = d->clear_stencil ? MTLLoadActionClear : MTLLoadActionLoad;
    r.stencilAttachment.clearStencil = d->stencil;
    r.stencilAttachment.storeAction = MTLStoreActionStore;
    d->pass = [[d->commands renderCommandEncoderWithDescriptor:r] retain];
    d->clear_color = d->clear_depth = d->clear_stencil = false;
    return d->pass;
}
// Run what there is, and wait for it if asked.
static void submit(struct device *d, bool wait) {
    if (d->clear_color || d->clear_depth) pass(d);
    end_pass(d);
    if (!d->commands) return;
    [d->commands commit];
    if (wait) [d->commands waitUntilCompleted];
    [d->commands release];
    d->commands = nil;
}

int w_IDirect3DDevice9_Clear(struct device *d, uint32_t count, const rect *rects, uint32_t flags, uint32_t color, float z, uint32_t stencil) {
    if (count) ONCE("Clear of parts clears all\n");
    @autoreleasepool {
        end_pass(d);
        if (flags & 1) {
            d->clear_color = true;
            d->color = MTLClearColorMake((color >> 16 & 255) / 255.0, (color >> 8 & 255) / 255.0, (color & 255) / 255.0, (color >> 24) / 255.0);
        }
        if (flags & 2) d->clear_depth = true, d->z = z;
        if (flags & 4) d->clear_stencil = true, d->stencil = stencil;
        pass(d);
    }
    return 0;
}
int w_IDirect3DDevice9_BeginScene(struct device *d) { return 0; }
int w_IDirect3DDevice9_EndScene(struct device *d) { return 0; }

// For tests: what was drawn, which the snapshot of a window does not show.
extern int bl_snapshot_taken;
static void snapshot_back(struct device *d) {
    const char *file = getenv("BINLIFT_SNAPSHOT");
    static double last;
    double now = CACurrentMediaTime();
    if (!file || now - last < 1) return;
    last = now;
    bl_snapshot_taken = 1;
    int width = d->present.width, height = d->present.height;
    id<MTLBuffer> pixels = [d->gpu newBufferWithLength:(NSUInteger)width * height * 4 options:MTLResourceStorageModeShared];
    id<MTLCommandBuffer> c = [d->queue commandBuffer];
    id<MTLBlitCommandEncoder> blit = [c blitCommandEncoder];
    [blit copyFromTexture:d->back->target sourceSlice:0 sourceLevel:0 sourceOrigin:MTLOriginMake(0, 0, 0)
               sourceSize:MTLSizeMake(width, height, 1) toBuffer:pixels destinationOffset:0
   destinationBytesPerRow:width * 4 destinationBytesPerImage:(NSUInteger)width * height * 4];
    [blit endEncoding];
    [c commit];
    [c waitUntilCompleted];
    CGColorSpaceRef colors = CGColorSpaceCreateDeviceRGB();
    CGContextRef cg = CGBitmapContextCreate(pixels.contents, width, height, 8, width * 4, colors,
                                            kCGBitmapByteOrder32Little | kCGImageAlphaNoneSkipFirst);
    CGImageRef image = CGBitmapContextCreateImage(cg);
    NSBitmapImageRep *rep = [[[NSBitmapImageRep alloc] initWithCGImage:image] autorelease];
    [[rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:@(file) atomically:YES];
    CGImageRelease(image), CGContextRelease(cg), CGColorSpaceRelease(colors);
    [pixels release];
}

int w_IDirect3DDevice9_Present(struct device *d, const rect *from, const rect *to, handle window, const void *dirty) {
    handle w = window ?: d->window;
    @autoreleasepool {
        NSView *view = w_window_surface(w);
        // A window that is not on the screen gives no surface to draw to.
        if (view && view.window.visible) {
            if (![view.layer isKindOfClass:CAMetalLayer.class]) {
                CAMetalLayer *layer = [CAMetalLayer layer];
                layer.device = d->gpu, layer.framebufferOnly = NO, layer.opaque = YES;
                view.layer = layer;
                view.wantsLayer = YES;
            }
            CAMetalLayer *layer = (CAMetalLayer *)view.layer;
            layer.drawableSize = CGSizeMake(d->present.width, d->present.height);
            layer.displaySyncEnabled = d->present.interval != 0x80000000;
            submit(d, false);
            snapshot_back(d);
            id<CAMetalDrawable> drawable = [layer nextDrawable];
            if (drawable) {
                id<MTLCommandBuffer> c = [d->queue commandBuffer];
                id<MTLBlitCommandEncoder> blit = [c blitCommandEncoder];
                [blit copyFromTexture:d->back->target sourceSlice:0 sourceLevel:0 sourceOrigin:MTLOriginMake(0, 0, 0)
                           sourceSize:MTLSizeMake(d->present.width, d->present.height, 1) toTexture:drawable.texture
                     destinationSlice:0 destinationLevel:0 destinationOrigin:MTLOriginMake(0, 0, 0)];
                [blit endEncoding];
                [c presentDrawable:drawable];
                [c commit];
            }
        } else {
            submit(d, false);
            snapshot_back(d);
        }
    }
    return 0;
}

int w_IDirect3DDevice9_Reset(struct device *d, struct present *p) {
    @autoreleasepool {
        submit(d, true);
        make_buffers(d, p);
        defaults(d);
    }
    return 0;
}

int w_IDirect3DDevice9_GetBackBuffer(struct device *d, uint32_t chain, uint32_t n, uint32_t type, struct surface **to) {
    give(to, d->back);
    return 0;
}
int w_IDirect3DDevice9_GetRenderTarget(struct device *d, uint32_t n, struct surface **to) {
    give(to, d->back);
    return 0;
}
int w_IDirect3DDevice9_SetRenderTarget(struct device *d, uint32_t n, struct surface *s) {
    if (!n && s == d->back) return 0;
    ONCE("drawing to anything but the back buffer is not implemented\n");
    return INVALIDCALL;
}
int w_IDirect3DDevice9_GetDepthStencilSurface(struct device *d, struct surface **to) {
    give(to, d->depth_surface);
    return 0;
}
int w_IDirect3DDevice9_SetDepthStencilSurface(struct device *d, struct surface *s) { return 0; }
int w_IDirect3DDevice9_CreateDepthStencilSurface(struct device *d, uint32_t width, uint32_t height, uint32_t format, uint32_t samples,
                                                uint32_t quality, int discard, struct surface **to, void *share) {
    *to = surface_new(width, height, format);
    return 0;
}
int w_IDirect3DDevice9_CreateOffscreenPlainSurface(struct device *d, uint32_t width, uint32_t height, uint32_t format, uint32_t pool,
                                                  struct surface **to, void *share) {
    if (!known_format(format) || blocks(format)) return INVALIDCALL;
    struct surface *s = surface_new(width, height, format);
    s->bytes = calloc(height, pitch_of(format, width));
    *to = s;
    return 0;
}
int w_IDirect3DDevice9_GetRenderTargetData(struct device *d, struct surface *from, struct surface *to) {
    if (!from->target || !to->bytes || from->width != to->width || from->height != to->height) return INVALIDCALL;
    @autoreleasepool {
        NSUInteger pitch = from->width * 4;
        id<MTLBuffer> read = [d->gpu newBufferWithLength:pitch * from->height options:MTLResourceStorageModeShared];
        end_pass(d);
        if (!d->commands) d->commands = [[d->queue commandBuffer] retain];
        id<MTLBlitCommandEncoder> blit = [d->commands blitCommandEncoder];
        [blit copyFromTexture:from->target sourceSlice:0 sourceLevel:0 sourceOrigin:MTLOriginMake(0, 0, 0)
                   sourceSize:MTLSizeMake(from->width, from->height, 1) toBuffer:read destinationOffset:0
               destinationBytesPerRow:pitch destinationBytesPerImage:pitch * from->height];
        [blit endEncoding];
        submit(d, true);
        memcpy(to->bytes, read.contents, pitch * from->height);
        [read release];
    }
    return 0;
}

// ---- Resources ----------------------------------------------------------------

int w_IDirect3DDevice9_CreateVertexBuffer(struct device *d, uint32_t length, uint32_t usage, uint32_t fvf, uint32_t pool,
                                         struct buffer **to, void *share) {
    *to = buffer_new("IDirect3DVertexBuffer9", length);
    (*to)->fvf = fvf;
    return 0;
}
int w_IDirect3DDevice9_CreateIndexBuffer(struct device *d, uint32_t length, uint32_t usage, uint32_t format, uint32_t pool,
                                        struct buffer **to, void *share) {
    *to = buffer_new("IDirect3DIndexBuffer9", length);
    (*to)->format = format;
    return 0;
}
int w_IDirect3DDevice9_CreateTexture(struct device *d, uint32_t width, uint32_t height, uint32_t levels, uint32_t usage, uint32_t format,
                                    uint32_t pool, struct texture **to, void *share) {
    if (!known_format(format) || usage & 3) {
        ONCE("a texture of format %u with usage %u is not implemented\n", format, usage);
        return INVALIDCALL;
    }
    static void **table;
    static const char *const names[] = {"QueryInterface", "AddRef", "Release", "GetDevice", "SetPrivateData", "GetPrivateData",
        "FreePrivateData", "SetPriority", "GetPriority", "PreLoad", "GetType", "SetLOD", "GetLOD", "GetLevelCount",
        "SetAutoGenFilterType", "GetAutoGenFilterType", "GenerateMipSubLevels", "GetLevelDesc", "GetSurfaceLevel", "LockRect",
        "UnlockRect", "AddDirtyRect"};
    if (!table) table = table_of("IDirect3DTexture9", names, 22);
    struct texture *t = object_new(sizeof *t, TEXTURE, table);
    t->width = width, t->height = height, t->format = format, t->changed = true;
    int most = 1;
    while ((width | height) >> most) most++;
    t->levels = levels && levels < most ? levels : most;
    for (int l = 0; l < t->levels; l++)
        t->bytes[l] = calloc(rows_of(format, level_size(height, l)), pitch_of(format, level_size(width, l)));
    *to = t;
    return 0;
}
int w_IDirect3DDevice9_CreateVertexDeclaration(struct device *d, const struct element *e, struct declaration **to) {
    static void **table;
    static const char *const names[] = {"QueryInterface", "AddRef", "Release", "GetDevice", "GetDeclaration"};
    if (!table) table = table_of("IDirect3DVertexDeclaration9", names, 5);
    struct declaration *v = object_new(sizeof *v, DECLARATION, table);
    for (; v->count < 63 && e[v->count].stream != 0xff; v->count++) v->elements[v->count] = e[v->count];
    *to = v;
    return 0;
}
int w_IDirect3DDevice9_CreateVertexShader(struct device *d, const uint32_t *code, struct shader **to) { return create_shader(d, code, to, false, NULL); }
int w_IDirect3DDevice9_CreatePixelShader(struct device *d, const uint32_t *code, struct shader **to) { return create_shader(d, code, to, true, NULL); }

// ---- State ----------------------------------------------------------------------

int w_IDirect3DDevice9_SetRenderState(struct device *d, uint32_t n, uint32_t v) {
    if (n < 256) d->states[n] = v;
    if (n == 52 && v) ONCE("stencil tests are not implemented\n");
    return 0;
}
int w_IDirect3DDevice9_GetRenderState(struct device *d, uint32_t n, uint32_t *v) {
    *v = n < 256 ? d->states[n] : 0;
    return 0;
}
int w_IDirect3DDevice9_SetTextureStageState(struct device *d, uint32_t stage, uint32_t n, uint32_t v) {
    if (stage < 8 && n < 33) d->stage[stage][n] = v;
    return 0;
}
int w_IDirect3DDevice9_GetTextureStageState(struct device *d, uint32_t stage, uint32_t n, uint32_t *v) {
    *v = stage < 8 && n < 33 ? d->stage[stage][n] : 0;
    return 0;
}
int w_IDirect3DDevice9_SetSamplerState(struct device *d, uint32_t n, uint32_t what, uint32_t v) {
    if (n < 16 && what < 14) d->sampler[n][what] = v;
    return 0;
}
int w_IDirect3DDevice9_GetSamplerState(struct device *d, uint32_t n, uint32_t what, uint32_t *v) {
    *v = n < 16 && what < 14 ? d->sampler[n][what] : 0;
    return 0;
}
static matrix *transform(struct device *d, uint32_t which) {
    static matrix unused;
    return which == 2 ? &d->view : which == 3 ? &d->projection : which == 256 ? &d->world
        : which >= 16 && which < 24 ? &d->texture_matrix[which - 16] : &unused;
}
// Row vectors: first `a`, then `b`.
static matrix times(const matrix *a, const matrix *b) {
    matrix r;
    for (int i = 0; i < 4; i++)
        for (int j = 0; j < 4; j++) {
            float s = 0;
            for (int k = 0; k < 4; k++) s += a->m[4 * i + k] * b->m[4 * k + j];
            r.m[4 * i + j] = s;
        }
    return r;
}
int w_IDirect3DDevice9_SetTransform(struct device *d, uint32_t which, const matrix *m) {
    *transform(d, which) = *m;
    return 0;
}
int w_IDirect3DDevice9_GetTransform(struct device *d, uint32_t which, matrix *m) {
    *m = *transform(d, which);
    return 0;
}
int w_IDirect3DDevice9_MultiplyTransform(struct device *d, uint32_t which, const matrix *m) {
    *transform(d, which) = times(m, transform(d, which));
    return 0;
}
int w_IDirect3DDevice9_SetViewport(struct device *d, const void *v) {
    memcpy(&d->viewport, v, sizeof d->viewport);
    return 0;
}
int w_IDirect3DDevice9_GetViewport(struct device *d, void *v) {
    memcpy(v, &d->viewport, sizeof d->viewport);
    return 0;
}
int w_IDirect3DDevice9_SetScissorRect(struct device *d, const rect *r) {
    d->scissor = *r;
    return 0;
}
int w_IDirect3DDevice9_GetScissorRect(struct device *d, rect *r) {
    *r = d->scissor;
    return 0;
}
int w_IDirect3DDevice9_SetMaterial(struct device *d, const float *m) {
    memcpy(d->material, m, sizeof d->material);
    return 0;
}
_Static_assert(sizeof(struct light) == 104, "D3DLIGHT9");
int w_IDirect3DDevice9_SetLight(struct device *d, uint32_t n, const struct light *light) {
    if (n >= 32 || !light) return INVALIDCALL;
    d->lights[n] = *light;
    return 0;
}
int w_IDirect3DDevice9_LightEnable(struct device *d, uint32_t n, int on) {
    if (n >= 32) return INVALIDCALL;
    // A light never set is white, shining along z.
    if (!d->lights[n].type) d->lights[n] = (struct light){3, {1, 1, 1, 0}, .direction = {0, 0, 1}};
    d->lit[n] = on;
    return 0;
}
int w_IDirect3DDevice9_SetTexture(struct device *d, uint32_t n, struct texture *t) {
    if (n < 16) HOLD(d->textures[n], t);
    return 0;
}
int w_IDirect3DDevice9_GetTexture(struct device *d, uint32_t n, struct texture **t) {
    give(t, n < 16 ? d->textures[n] : NULL);
    return 0;
}
int w_IDirect3DDevice9_SetStreamSource(struct device *d, uint32_t n, struct buffer *b, uint32_t offset, uint32_t stride) {
    if (n >= 4) return INVALIDCALL;
    HOLD(d->streams[n].buffer, b);
    d->streams[n].offset = offset, d->streams[n].stride = stride;
    return 0;
}
int w_IDirect3DDevice9_SetIndices(struct device *d, struct buffer *b) {
    HOLD(d->indices, b);
    return 0;
}
int w_IDirect3DDevice9_SetFVF(struct device *d, uint32_t fvf) {
    d->fvf = fvf;
    if (fvf) HOLD(d->declaration, NULL);
    return 0;
}
int w_IDirect3DDevice9_GetFVF(struct device *d, uint32_t *fvf) {
    *fvf = d->fvf;
    return 0;
}
int w_IDirect3DDevice9_SetVertexDeclaration(struct device *d, struct declaration *v) {
    HOLD(d->declaration, v);
    if (v) d->fvf = 0;
    return 0;
}
int w_IDirect3DDevice9_SetVertexShader(struct device *d, struct shader *s) {
    HOLD(d->vs, s);
    return 0;
}
int w_IDirect3DDevice9_SetPixelShader(struct device *d, struct shader *s) {
    HOLD(d->ps, s);
    return 0;
}
static int set_constants(float (*to)[4], int room, uint32_t start, const float *v, uint32_t count) {
    if (start + count > room) return INVALIDCALL;
    memcpy(to[start], v, count * 16);
    return 0;
}
int w_IDirect3DDevice9_SetVertexShaderConstantF(struct device *d, uint32_t start, const float *v, uint32_t count) {
    return set_constants(d->vs_constants, 256, start, v, count);
}
int w_IDirect3DDevice9_SetPixelShaderConstantF(struct device *d, uint32_t start, const float *v, uint32_t count) {
    return set_constants(d->ps_constants, 224, start, v, count);
}
int w_IDirect3DDevice9_SetVertexShaderConstantI(struct device *d, uint32_t start, const int *v, uint32_t count) { return 0; }
int w_IDirect3DDevice9_SetVertexShaderConstantB(struct device *d, uint32_t start, const int *v, uint32_t count) { return 0; }
int w_IDirect3DDevice9_SetPixelShaderConstantI(struct device *d, uint32_t start, const int *v, uint32_t count) { return 0; }
int w_IDirect3DDevice9_SetPixelShaderConstantB(struct device *d, uint32_t start, const int *v, uint32_t count) { return 0; }

// ---- The rest a program asks of a device ----------------------------------------

int w_IDirect3DDevice9_TestCooperativeLevel(struct device *d) { return 0; }
int w_IDirect3DDevice9_GetAvailableTextureMem(struct device *d) { return 0x40000000; }
int w_IDirect3DDevice9_EvictManagedResources(struct device *d) { return 0; }
int w_IDirect3DDevice9_GetDirect3D(struct device *d, struct object **to) {
    give(to, d->factory);
    return 0;
}
int w_IDirect3DDevice9_GetDeviceCaps(struct device *d, uint32_t *to) {
    capabilities(to);
    return 0;
}
int w_IDirect3DDevice9_GetDisplayMode(struct device *d, uint32_t chain, uint32_t *to) {
    mode(to);
    return 0;
}
int w_IDirect3DDevice9_ShowCursor(struct device *d, int show) { return 1; }
void w_IDirect3DDevice9_SetCursorPosition(struct device *d, int x, int y, uint32_t flags) {}
void w_IDirect3DDevice9_SetGammaRamp(struct device *d, uint32_t chain, uint32_t flags, const void *ramp) {}
int w_IDirect3DDevice9_SetDialogBoxMode(struct device *d, int on) { return 0; }
int w_IDirect3DDevice9_SetSoftwareVertexProcessing(struct device *d, int on) { return 0; }
int w_IDirect3DDevice9_ValidateDevice(struct device *d, uint32_t *passes) {
    *passes = 1;
    return 0;
}
int w_IDirect3DDevice9_CreateQuery(struct device *d, uint32_t type, void **to) { return NOTAVAILABLE; }

// ---- Drawing --------------------------------------------------------------------

// Where the vertices keep one of their attributes.
struct slot { uint8_t stream; uint16_t offset; MTLVertexFormat format; };
struct layout { struct slot at[17]; bool transformed; };

static void layout_of_fvf(uint32_t fvf, struct layout *l) {
    uint32_t position = fvf & 0x400e, offset = 0;
    l->transformed = position == 4;
    l->at[0] = (struct slot){0, 0, l->transformed ? MTLVertexFormatFloat4 : MTLVertexFormatFloat3};
    // Blend weights follow the position in some formats; they are passed over.
    offset = l->transformed || position == 0x4002 ? 16 : position >= 6 ? 12 + 4 * ((position - 4) / 2) : 12;
    if (fvf & 0x10) l->at[1] = (struct slot){0, offset, MTLVertexFormatFloat3}, offset += 12;
    if (fvf & 0x20) offset += 4;
    if (fvf & 0x40) l->at[2] = (struct slot){0, offset, MTLVertexFormatUChar4Normalized_BGRA}, offset += 4;
    if (fvf & 0x80) l->at[3] = (struct slot){0, offset, MTLVertexFormatUChar4Normalized_BGRA}, offset += 4;
    for (int i = 0; i < (fvf >> 8 & 15) && i < 8; i++) {
        static const int sizes[] = {2, 3, 4, 1};
        static const MTLVertexFormat formats[] = {MTLVertexFormatFloat2, MTLVertexFormatFloat3, MTLVertexFormatFloat4, MTLVertexFormatFloat};
        int code = fvf >> (16 + 2 * i) & 3;
        l->at[4 + i] = (struct slot){0, offset, formats[code]}, offset += 4 * sizes[code];
    }
}

static MTLVertexFormat format_of(int type) {
    switch (type) {
    case 0: return MTLVertexFormatFloat;
    case 1: return MTLVertexFormatFloat2;
    case 2: return MTLVertexFormatFloat3;
    case 3: return MTLVertexFormatFloat4;
    case 4: return MTLVertexFormatUChar4Normalized_BGRA;
    case 8: return MTLVertexFormatUChar4Normalized;
    case 9: return MTLVertexFormatShort2Normalized;
    case 10: return MTLVertexFormatShort4Normalized;
    case 11: return MTLVertexFormatUShort2Normalized;
    case 12: return MTLVertexFormatUShort4Normalized;
    case 15: return MTLVertexFormatHalf2;
    case 16: return MTLVertexFormatHalf4;
    default: return MTLVertexFormatInvalid;
    }
}
static void layout_of_declaration(const struct declaration *v, struct layout *l) {
    for (int i = 0; i < v->count; i++) {
        const struct element *e = &v->elements[i];
        int at = attribute_of(e->usage, e->index);
        MTLVertexFormat f = format_of(e->type);
        if (f == MTLVertexFormatInvalid) ONCE("vertex data of type %d is not implemented\n", e->type);
        if (at < 0 || f == MTLVertexFormatInvalid || e->stream >= 4) continue;
        l->at[at] = (struct slot){e->stream, e->offset, f};
        if (e->usage == 9) l->transformed = true;
    }
}

// The stages that stand in for shaders a program does not set.
// What the fixed vertex function is given.
struct fixed_uniforms {
    matrix wvp, world;
    float viewport[4], half[2];
    int transformed, lighting;
    float diffuse[4], ambient[4], emissive[4], global[4];
    // Whether each colour comes from the material, or a colour of the vertex.
    int diffuse_from, ambient_from, emissive_from, lights;
};
struct fixed_light { float diffuse[4], ambient[4], position[4], direction[4], attenuation[4], cone[4]; };

static NSString *fixed_vertex(void) {
    return @"#include <metal_stdlib>\nusing namespace metal;\n" VARYINGS
    "struct In { float4 a0 [[attribute(0)]]; float4 a1 [[attribute(1)]]; float4 a2 [[attribute(2)]]; float4 a3 [[attribute(3)]];\n"
    " float4 a4 [[attribute(4)]]; float4 a5 [[attribute(5)]]; };\n"
    "struct U { float4x4 wvp, world; float4 viewport; float2 half_pixel; int transformed, lighting;\n"
    " float4 diffuse, ambient, emissive, global; int diffuse_from, ambient_from, emissive_from, lights; };\n"
    "struct L { float4 diffuse, ambient, position, direction, attenuation, cone; };\n"
    "static float4 source(int from, float4 material, float4 one, float4 two) { return from == 1 ? one : from == 2 ? two : material; }\n"
    "vertex V shade(In v [[stage_in]], constant U &u [[buffer(10)]], constant L *lights [[buffer(13)]]) {\n"
    "  V out = {}; out.size = 1;\n"
    "  out.color0 = v.a2; out.color1 = v.a3; out.t0 = v.a4; out.t1 = v.a5;\n"
    "  if (u.transformed) {\n"
    "    float w = v.a0.w != 0 ? 1 / v.a0.w : 1;\n"
    "    float2 p = (v.a0.xy + 0.5 - u.viewport.xy) / u.viewport.zw;\n"
    "    out.position = float4(float3(p.x * 2 - 1, 1 - p.y * 2, v.a0.z) * w, w);\n"
    "    return out;\n"
    "  }\n"
    "  out.position = u.wvp * float4(v.a0.xyz, 1);\n"
    "  out.position.x -= u.half_pixel.x * out.position.w; out.position.y += u.half_pixel.y * out.position.w;\n"
    "  if (!u.lighting) return out;\n"
    "  float3 at = (u.world * float4(v.a0.xyz, 1)).xyz, n = (u.world * float4(v.a1.xyz, 0)).xyz;\n"
    "  n = dot(n, n) > 0 ? normalize(n) : n;\n"
    "  float4 diffuse = source(u.diffuse_from, u.diffuse, v.a2, v.a3), ambient = source(u.ambient_from, u.ambient, v.a2, v.a3);\n"
    "  float3 c = source(u.emissive_from, u.emissive, v.a2, v.a3).rgb + ambient.rgb * u.global.rgb;\n"
    "  for (int i = 0; i < u.lights; i++) {\n"
    "    constant L &l = lights[i];\n"
    "    int type = int(l.position.w);\n"
    "    float3 to = type == 3 ? -l.direction.xyz : l.position.xyz - at;\n"
    "    float far = length(to), strength = 1;\n"
    "    to = far > 0 ? to / far : to;\n"
    "    if (type != 3) {\n"
    "      float fades = l.attenuation.x + l.attenuation.y * far + l.attenuation.z * far * far;\n"
    "      strength = far > l.direction.w ? 0 : fades > 0 ? 1 / fades : 1;\n"
    "    }\n"
    "    if (type == 2) {\n"
    "      float within = dot(-to, normalize(l.direction.xyz));\n"
    "      strength *= within > l.cone.x ? 1 : within <= l.cone.y ? 0 : pow((within - l.cone.y) / (l.cone.x - l.cone.y), l.attenuation.w);\n"
    "    }\n"
    "    c += strength * (ambient.rgb * l.ambient.rgb + diffuse.rgb * l.diffuse.rgb * max(dot(n, to), 0.0));\n"
    "  }\n"
    "  out.color0 = float4(saturate(c), diffuse.a); out.color1 = 0;\n"
    "  return out;\n}\n";
}

// ---- The texture stages ---------------------------------------------------------

static bool reads_texture(const uint32_t *t) {
    for (int k = 0; k < 7; k++) {
        static const int which[] = {2, 3, 5, 6, 26, 27};
        if (k < 6 && (t[which[k]] & 15) == 2) return true;
    }
    return t[1] == 13 || t[1] == 15 || t[4] == 13 || t[4] == 15;
}
// How many stages combine, and which of them have a texture to read.
static int stages_of(struct device *d, uint32_t *textured) {
    int n = 0;
    *textured = 0;
    for (; n < 8 && d->stage[n][1] != 1; n++) {
        if (!reads_texture(d->stage[n])) continue;
        if (d->textures[n]) *textured |= 1u << n;
    }
    return n;
}
static NSString *argument(uint32_t a, bool textured) {
    static NSString *const names[] = {@"in.color0", @"current", @"texel", @"tfactor", @"in.color1", @"temp", @"float4(1)"};
    uint32_t n = a & 15;
    NSString *v = n == 2 && !textured ? @"current" : names[n < 7 ? n : 0];
    if (a & 0x20) v = [v stringByAppendingString:@".aaaa"];
    if (a & 0x10) v = [NSString stringWithFormat:@"(1 - %@)", v];
    return v;
}
static NSString *operation(uint32_t op, NSString *a, NSString *b, NSString *c) {
    NSString *f;
    switch (op) {
    case 2: return a;
    case 3: return b;
    case 4: f = @"A * B"; break;
    case 5: f = @"2 * A * B"; break;
    case 6: f = @"4 * A * B"; break;
    case 7: f = @"A + B"; break;
    case 8: f = @"A + B - 0.5"; break;
    case 9: f = @"2 * (A + B - 0.5)"; break;
    case 10: f = @"A - B"; break;
    case 11: f = @"A + B - A * B"; break;
    case 12: f = @"mix(B, A, in.color0.a)"; break;
    case 13: f = @"mix(B, A, texel.a)"; break;
    case 14: f = @"mix(B, A, tfactor.a)"; break;
    case 15: f = @"A + B * (1 - texel.a)"; break;
    case 16: f = @"mix(B, A, current.a)"; break;
    case 18: f = @"A + A.a * B"; break;
    case 19: f = @"A * B + A.a"; break;
    case 20: f = @"(1 - A.a) * B + A"; break;
    case 21: f = @"(1 - A) * B + A.a"; break;
    case 24: f = @"float4(4 * dot(A.rgb - 0.5, B.rgb - 0.5))"; break;
    case 25: f = @"C + A * B"; break;
    case 26: f = @"C * A + (1 - C) * B"; break;
    default:
        ONCE("texture operation %u is not implemented\n", op);
        f = @"A * B";
    }
    // The names are put in last, so that one is not taken for part of another.
    f = [f stringByReplacingOccurrencesOfString:@"A" withString:@"\1"];
    f = [f stringByReplacingOccurrencesOfString:@"B" withString:@"\2"];
    f = [f stringByReplacingOccurrencesOfString:@"C" withString:@"\3"];
    f = [f stringByReplacingOccurrencesOfString:@"\1" withString:a];
    f = [f stringByReplacingOccurrencesOfString:@"\2" withString:b];
    f = [f stringByReplacingOccurrencesOfString:@"\3" withString:c];
    return [NSString stringWithFormat:@"saturate(%@)", f];
}
static NSString *fixed_fragment(struct device *d, int stages, uint32_t textured) {
    NSMutableString *out = [NSMutableString stringWithString:@"#include <metal_stdlib>\nusing namespace metal;\n" VARYINGS
        "static bool alpha_passes(float a, float4 t) {\n  int f = int(t.y); float v = rint(a * 255), r = t.x;\n"
        "  return f == 8 || (f == 2 && v < r) || (f == 3 && v == r) || (f == 4 && v <= r) || (f == 5 && v > r) || (f == 6 && v != r) || (f == 7 && v >= r);\n}\n"
        "fragment float4 shade(F in [[stage_in]], constant float4 &alpha [[buffer(11)]], constant float4 &tfactor [[buffer(12)]]"];
    for (int i = 0; i < 8; i++)
        if (textured >> i & 1) [out appendFormat:@", texture2d<float> tex%d [[texture(%d)]], sampler smp%d [[sampler(%d)]]", i, i, i, i];
    [out appendString:@") {\n  float4 current = in.color0, temp = 0;\n"];
    for (int i = 0; i < stages; i++) {
        const uint32_t *t = d->stage[i];
        bool has = textured >> i & 1;
        [out appendString:@"  {\n"];
        if (has) [out appendFormat:@"    float4 texel = tex%d.sample(smp%d, in.t%d.xy);\n", i, i, (t[11] & 0xffff) == 1];
        else [out appendString:@"    float4 texel = current;\n"];
        NSString *color = operation(t[1], argument(t[2], has), argument(t[3], has), argument(t[26], has));
        // An alpha that is turned off keeps what was there.
        NSString *alpha = t[4] == 1 ? @"current" : operation(t[4], argument(t[5], has), argument(t[6], has), argument(t[27], has));
        [out appendFormat:@"    %@ = float4((%@).rgb, (%@).a);\n  }\n", t[28] == 5 ? @"temp" : @"current", color, alpha];
    }
    [out appendString:@"  if (!alpha_passes(current.a, alpha)) discard_fragment();\n  return current;\n}\n"];
    return out;
}

static void set_lighting(struct device *d, id<MTLRenderCommandEncoder> e, struct fixed_uniforms *u, const struct layout *l) {
    static struct fixed_light lights[8];
    int n = 0;
    for (int i = 0; i < 32 && n < 8; i++) {
        if (!d->lit[i]) continue;
        const struct light *s = &d->lights[i];
        struct fixed_light *to = &lights[n++];
        memcpy(to->diffuse, s->diffuse, 16), memcpy(to->ambient, s->ambient, 16);
        memcpy(to->position, s->position, 12), to->position[3] = s->type;
        memcpy(to->direction, s->direction, 12), to->direction[3] = s->range;
        memcpy(to->attenuation, s->attenuation, 12), to->attenuation[3] = s->falloff;
        to->cone[0] = cosf(s->theta / 2), to->cone[1] = cosf(s->phi / 2);
    }
    u->lights = n;
    u->lighting = d->states[137] != 0;
    memcpy(u->diffuse, d->material, 16), memcpy(u->ambient, d->material + 4, 16), memcpy(u->emissive, d->material + 12, 16);
    uint32_t a = d->states[139];
    u->global[0] = (a >> 16 & 255) / 255.f, u->global[1] = (a >> 8 & 255) / 255.f, u->global[2] = (a & 255) / 255.f;
    // A colour comes from the vertex only if the vertex has it.
#define FROM(state) (d->states[141] && ((d->states[state] == 1 && l->at[2].format) || (d->states[state] == 2 && l->at[3].format)) ? d->states[state] : 0)
    u->diffuse_from = FROM(145), u->ambient_from = FROM(147), u->emissive_from = FROM(148);
    [e setVertexBytes:lights length:sizeof lights atIndex:13];
}

static id<MTLFunction> fixed_function(struct device *d, NSString *text) {
    id<MTLFunction> f = d->fixed[text];
    if (f) return f;
    struct shader s = {0};
    if (!compile(d->gpu, &s, text)) return nil;
    d->fixed[text] = s.function;
    [s.function release];
    [s.library release];
    return d->fixed[text];
}

static MTLBlendFactor factor(uint32_t f) {
    static const MTLBlendFactor all[] = {MTLBlendFactorOne, MTLBlendFactorZero, MTLBlendFactorOne, MTLBlendFactorSourceColor,
        MTLBlendFactorOneMinusSourceColor, MTLBlendFactorSourceAlpha, MTLBlendFactorOneMinusSourceAlpha, MTLBlendFactorDestinationAlpha,
        MTLBlendFactorOneMinusDestinationAlpha, MTLBlendFactorDestinationColor, MTLBlendFactorOneMinusDestinationColor,
        MTLBlendFactorSourceAlphaSaturated};
    return f < 12 ? all[f] : MTLBlendFactorOne;
}

// Set everything a draw needs but its vertices. False if it cannot be drawn.
static bool prepare(struct device *d, const uint32_t *strides) {
    struct layout l = {0};
    if (d->declaration) layout_of_declaration(d->declaration, &l);
    else if (d->fvf) layout_of_fvf(d->fvf, &l);
    else return false;
    struct shader *vs = l.transformed ? NULL : d->vs, *ps = d->ps;
    uint32_t textured = 0;
    int stages = ps ? 0 : stages_of(d, &textured);
    uint32_t reads = vs ? vs->inputs : 1u << 0 | 1u << 1 | 1u << 2 | 1u << 3 | 1u << 4 | 1u << 5;

    id<MTLFunction> vertex = vs ? vs->function : fixed_function(d, fixed_vertex());
    id<MTLFunction> fragment = ps ? ps->function : fixed_function(d, fixed_fragment(d, stages, textured));
    if (!vertex || !fragment) return false;

    MTLVertexDescriptor *v = [MTLVertexDescriptor vertexDescriptor];
    NSMutableString *key = [NSMutableString stringWithFormat:@"%p %p", vertex, fragment];
    bool filled = false;
    for (int i = 0; i <= 16; i++) {
        if (!(reads >> i & 1)) continue;
        struct slot s = l.at[i];
        if (s.format) {
            v.attributes[i].format = s.format, v.attributes[i].offset = s.offset, v.attributes[i].bufferIndex = s.stream;
            if (strides[s.stream] % 4 || s.offset % 4 || !strides[s.stream]) {
                ONCE("vertices of %u bytes with an attribute at %u are not implemented\n", strides[s.stream], s.offset);
                return false;
            }
            v.layouts[s.stream].stride = strides[s.stream];
            [key appendFormat:@" %d:%d,%d,%lu,%u", i, s.stream, s.offset, (unsigned long)s.format, strides[s.stream]];
        } else {
            // What the vertices do not have: white for the colour, else nought.
            v.attributes[i].format = MTLVertexFormatFloat4, v.attributes[i].offset = i == 2 ? 0 : 16, v.attributes[i].bufferIndex = 8;
            filled = true;
            [key appendFormat:@" %d-", i];
        }
    }
    if (filled) v.layouts[8].stride = 32, v.layouts[8].stepFunction = MTLVertexStepFunctionConstant, v.layouts[8].stepRate = 0;
    uint32_t blend = d->states[27], from = d->states[19], to = d->states[20], op = d->states[171], mask = d->states[168];
    [key appendFormat:@" %u,%u,%u,%u,%u", blend, from, to, op, mask];
    id<MTLRenderPipelineState> pipeline = d->pipelines[key];
    if (!pipeline) {
        MTLRenderPipelineDescriptor *p = [[MTLRenderPipelineDescriptor new] autorelease];
        p.vertexFunction = vertex, p.fragmentFunction = fragment, p.vertexDescriptor = v;
        MTLRenderPipelineColorAttachmentDescriptor *c = p.colorAttachments[0];
        c.pixelFormat = MTLPixelFormatBGRA8Unorm;
        c.writeMask = (mask & 1 ? MTLColorWriteMaskRed : 0) | (mask & 2 ? MTLColorWriteMaskGreen : 0)
            | (mask & 4 ? MTLColorWriteMaskBlue : 0) | (mask & 8 ? MTLColorWriteMaskAlpha : 0);
        if (blend) {
            c.blendingEnabled = YES;
            c.sourceRGBBlendFactor = c.sourceAlphaBlendFactor = factor(from);
            c.destinationRGBBlendFactor = c.destinationAlphaBlendFactor = factor(to);
            c.rgbBlendOperation = c.alphaBlendOperation = op >= 1 && op <= 5 ? (MTLBlendOperation[]){MTLBlendOperationAdd,
                MTLBlendOperationSubtract, MTLBlendOperationReverseSubtract, MTLBlendOperationMin, MTLBlendOperationMax}[op - 1] : MTLBlendOperationAdd;
        }
        p.depthAttachmentPixelFormat = p.stencilAttachmentPixelFormat = MTLPixelFormatDepth32Float_Stencil8;
        NSError *error = nil;
        pipeline = [[d->gpu newRenderPipelineStateWithDescriptor:p error:&error] autorelease];
        if (!pipeline) {
            ONCE("Metal does not accept a pipeline: %s\n", error.localizedDescription.UTF8String);
            return false;
        }
        d->pipelines[key] = pipeline;
    }

    id<MTLRenderCommandEncoder> e = pass(d);
    [e setRenderPipelineState:pipeline];
    if (filled) {
        static const float defaults[8] = {1, 1, 1, 1, 0, 0, 0, 0};
        [e setVertexBytes:defaults length:sizeof defaults atIndex:8];
    }

    bool depth = d->states[7], write = depth && d->states[14];
    uint32_t compare = depth ? d->states[23] : 8;
    NSNumber *dk = @(compare << 1 | write);
    id<MTLDepthStencilState> ds = d->depths[dk];
    if (!ds) {
        MTLDepthStencilDescriptor *desc = [[MTLDepthStencilDescriptor new] autorelease];
        desc.depthCompareFunction = compare >= 1 && compare <= 8 ? compare - 1 : MTLCompareFunctionAlways;
        desc.depthWriteEnabled = write;
        d->depths[dk] = ds = [[d->gpu newDepthStencilStateWithDescriptor:desc] autorelease];
    }
    [e setDepthStencilState:ds];
    [e setFrontFacingWinding:MTLWindingClockwise];
    [e setCullMode:d->states[22] == 3 ? MTLCullModeBack : d->states[22] == 2 ? MTLCullModeFront : MTLCullModeNone];
    [e setTriangleFillMode:d->states[8] == 2 ? MTLTriangleFillModeLines : MTLTriangleFillModeFill];
    [e setViewport:(MTLViewport){d->viewport.x, d->viewport.y, d->viewport.width, d->viewport.height, d->viewport.near, d->viewport.far}];
    rect r = {0, 0, d->present.width, d->present.height};
    if (d->states[174]) {
        if (d->scissor.left > r.left) r.left = d->scissor.left;
        if (d->scissor.top > r.top) r.top = d->scissor.top;
        if (d->scissor.right < r.right) r.right = d->scissor.right;
        if (d->scissor.bottom < r.bottom) r.bottom = d->scissor.bottom;
        if (r.right <= r.left || r.bottom <= r.top) return false;
    }
    [e setScissorRect:(MTLScissorRect){r.left, r.top, r.right - r.left, r.bottom - r.top}];

    float half[2] = {1.0f / (d->viewport.width ?: 1), 1.0f / (d->viewport.height ?: 1)};
    if (vs) {
        [e setVertexBytes:d->vs_constants length:sizeof d->vs_constants atIndex:10];
        [e setVertexBytes:half length:sizeof half atIndex:11];
    } else {
        struct fixed_uniforms u = {0};
        matrix wv = times(&d->world, &d->view);
        u.wvp = times(&wv, &d->projection);
        u.world = d->world;
        u.viewport[0] = d->viewport.x, u.viewport[1] = d->viewport.y, u.viewport[2] = d->viewport.width, u.viewport[3] = d->viewport.height;
        u.half[0] = half[0], u.half[1] = half[1], u.transformed = l.transformed;
        set_lighting(d, e, &u, &l);
        [e setVertexBytes:&u length:sizeof u atIndex:10];
    }
    float alpha[4] = {d->states[24] & 255, d->states[15] ? d->states[25] : 8, 0, 0};
    [e setFragmentBytes:alpha length:sizeof alpha atIndex:11];
    if (ps) {
        [e setFragmentBytes:d->ps_constants length:sizeof d->ps_constants atIndex:10];
    } else {
        uint32_t t = d->states[60];
        float tfactor[4] = {(t >> 16 & 255) / 255.f, (t >> 8 & 255) / 255.f, (t & 255) / 255.f, (t >> 24) / 255.f};
        [e setFragmentBytes:tfactor length:sizeof tfactor atIndex:12];
    }
    uint32_t samplers = ps ? ps->samplers : textured;
    for (int i = 0; i < 16; i++) {
        if (!(samplers >> i & 1)) continue;
        id<MTLTexture> texture = d->textures[i] ? upload(d, d->textures[i]) : nil;
        const uint32_t *s = d->sampler[i];
        NSNumber *sk = @(s[1] | s[2] << 4 | s[5] << 8 | s[6] << 12 | s[7] << 16);
        id<MTLSamplerState> sampler = d->samplers[sk];
        if (!sampler) {
            MTLSamplerDescriptor *desc = [[MTLSamplerDescriptor new] autorelease];
            static const MTLSamplerAddressMode modes[] = {MTLSamplerAddressModeRepeat, MTLSamplerAddressModeRepeat,
                MTLSamplerAddressModeMirrorRepeat, MTLSamplerAddressModeClampToEdge, MTLSamplerAddressModeClampToBorderColor};
            desc.sAddressMode = modes[s[1] < 5 ? s[1] : 0], desc.tAddressMode = modes[s[2] < 5 ? s[2] : 0];
            desc.magFilter = s[5] >= 2 ? MTLSamplerMinMagFilterLinear : MTLSamplerMinMagFilterNearest;
            desc.minFilter = s[6] >= 2 ? MTLSamplerMinMagFilterLinear : MTLSamplerMinMagFilterNearest;
            desc.mipFilter = s[7] == 0 ? MTLSamplerMipFilterNotMipmapped : s[7] >= 2 ? MTLSamplerMipFilterLinear : MTLSamplerMipFilterNearest;
            d->samplers[sk] = sampler = [[d->gpu newSamplerStateWithDescriptor:desc] autorelease];
        }
        [e setFragmentTexture:texture atIndex:i];
        [e setFragmentSamplerState:sampler atIndex:i];
    }
    return true;
}

static id<MTLBuffer> copy_of(struct device *d, struct buffer *b) {
    if (b->changed || !b->copy) {
        // A new one each time: what is already drawn keeps the old.
        [b->copy release];
        b->copy = [d->gpu newBufferWithBytes:b->bytes length:b->length ?: 4 options:MTLResourceStorageModeShared];
        b->changed = false;
    }
    return b->copy;
}

static int vertices_of(uint32_t type, uint32_t n) {
    return type == 1 ? n : type == 2 ? 2 * n : type == 3 ? n + 1 : type == 4 ? 3 * n : n + 2;
}

// Draw `count` vertices from `first`, or as `indices` of `size` bytes say.
static void draw(struct device *d, uint32_t type, uint32_t primitives, uint32_t first, const void *indices, int size,
                 id<MTLBuffer> index_buffer, uint32_t index_offset, int base) {
    static const MTLPrimitiveType types[] = {0, MTLPrimitiveTypePoint, MTLPrimitiveTypeLine, MTLPrimitiveTypeLineStrip,
        MTLPrimitiveTypeTriangle, MTLPrimitiveTypeTriangleStrip, MTLPrimitiveTypeTriangle};
    id<MTLRenderCommandEncoder> e = d->pass;
    uint32_t count = vertices_of(type, primitives);
    if (type == 6) {   // Metal has no fans: list their triangles.
        uint32_t *list = malloc(primitives * 12);
        for (uint32_t i = 0; i < primitives; i++) {
            uint32_t three[3] = {0, i + 1, i + 2};
            for (int k = 0; k < 3; k++)
                list[3 * i + k] = !indices ? first + three[k] : size == 2 ? ((const uint16_t *)indices)[three[k]] : ((const uint32_t *)indices)[three[k]];
        }
        id<MTLBuffer> fan = [[d->gpu newBufferWithBytes:list length:primitives * 12 options:MTLResourceStorageModeShared] autorelease];
        free(list);
        [e drawIndexedPrimitives:types[type] indexCount:primitives * 3 indexType:MTLIndexTypeUInt32 indexBuffer:fan indexBufferOffset:0
                   instanceCount:1 baseVertex:base baseInstance:0];
    } else if (indices) {
        if (!index_buffer)
            index_buffer = [[d->gpu newBufferWithBytes:indices length:count * size options:MTLResourceStorageModeShared] autorelease];
        [e drawIndexedPrimitives:types[type] indexCount:count indexType:size == 2 ? MTLIndexTypeUInt16 : MTLIndexTypeUInt32
                     indexBuffer:index_buffer indexBufferOffset:index_offset instanceCount:1 baseVertex:base baseInstance:0];
    } else {
        [e drawPrimitives:types[type] vertexStart:first vertexCount:count];
    }
}

static int draw_streams(struct device *d, uint32_t type, uint32_t primitives, uint32_t first, bool indexed, uint32_t start, int base) {
    if (type < 1 || type > 6 || !primitives) return INVALIDCALL;
    if (indexed && !d->indices) return INVALIDCALL;
    @autoreleasepool {
        uint32_t strides[4];
        for (int i = 0; i < 4; i++) strides[i] = d->streams[i].stride;
        if (!prepare(d, strides)) return 0;
        for (int i = 0; i < 4; i++)
            if (d->streams[i].buffer)
                [d->pass setVertexBuffer:copy_of(d, d->streams[i].buffer) offset:d->streams[i].offset atIndex:i];
        if (!indexed) {
            draw(d, type, primitives, first, NULL, 0, nil, 0, 0);
        } else {
            struct buffer *b = d->indices;
            int size = b->format == INDEX16 ? 2 : 4;
            if ((uint64_t)(start + vertices_of(type, primitives)) * size > b->length) return INVALIDCALL;
            draw(d, type, primitives, 0, b->bytes + start * size, size, copy_of(d, b), start * size, base);
        }
    }
    return 0;
}
int w_IDirect3DDevice9_DrawPrimitive(struct device *d, uint32_t type, uint32_t start, uint32_t primitives) {
    return draw_streams(d, type, primitives, start, false, 0, 0);
}
int w_IDirect3DDevice9_DrawIndexedPrimitive(struct device *d, uint32_t type, int base, uint32_t min, uint32_t count,
                                           uint32_t start, uint32_t primitives) {
    return draw_streams(d, type, primitives, 0, true, start, base);
}
static int draw_memory(struct device *d, uint32_t type, uint32_t primitives, const void *vertices, uint32_t stride,
                       uint32_t count, const void *indices, int size) {
    if (type < 1 || type > 6 || !primitives || !vertices) return INVALIDCALL;
    @autoreleasepool {
        uint32_t strides[4] = {stride};
        if (!prepare(d, strides)) return 0;
        id<MTLBuffer> b = [[d->gpu newBufferWithBytes:vertices length:(NSUInteger)stride * count options:MTLResourceStorageModeShared] autorelease];
        [d->pass setVertexBuffer:b offset:0 atIndex:0];
        draw(d, type, primitives, 0, indices, size, nil, 0, 0);
    }
    return 0;
}
int w_IDirect3DDevice9_DrawPrimitiveUP(struct device *d, uint32_t type, uint32_t primitives, const void *vertices, uint32_t stride) {
    int result = draw_memory(d, type, primitives, vertices, stride, vertices_of(type, primitives), NULL, 0);
    // These leave stream 0 unset.
    HOLD(d->streams[0].buffer, NULL);
    return result;
}
int w_IDirect3DDevice9_DrawIndexedPrimitiveUP(struct device *d, uint32_t type, uint32_t min, uint32_t count, uint32_t primitives,
                                             const void *indices, uint32_t format, const void *vertices, uint32_t stride) {
    int result = draw_memory(d, type, primitives, vertices, stride, min + count, indices, format == INDEX16 ? 2 : 4);
    HOLD(d->streams[0].buffer, NULL);
    HOLD(d->indices, NULL);
    return result;
}

// ---- Not written yet ------------------------------------------------------

int w_IDirect3D9_RegisterSoftwareDevice(void *o) { return missing("IDirect3D9_RegisterSoftwareDevice"); }
int w_IDirect3DDevice9_GetCreationParameters(void *o) { return missing("IDirect3DDevice9_GetCreationParameters"); }
int w_IDirect3DDevice9_SetCursorProperties(void *o) { return missing("IDirect3DDevice9_SetCursorProperties"); }
int w_IDirect3DDevice9_CreateAdditionalSwapChain(void *o) { return missing("IDirect3DDevice9_CreateAdditionalSwapChain"); }
int w_IDirect3DDevice9_GetSwapChain(void *o) { return missing("IDirect3DDevice9_GetSwapChain"); }
int w_IDirect3DDevice9_GetNumberOfSwapChains(void *o) { return missing("IDirect3DDevice9_GetNumberOfSwapChains"); }
int w_IDirect3DDevice9_GetRasterStatus(void *o) { return missing("IDirect3DDevice9_GetRasterStatus"); }
int w_IDirect3DDevice9_GetGammaRamp(void *o) { return missing("IDirect3DDevice9_GetGammaRamp"); }
int w_IDirect3DDevice9_CreateVolumeTexture(void *o) { return missing("IDirect3DDevice9_CreateVolumeTexture"); }
int w_IDirect3DDevice9_CreateCubeTexture(void *o) { return missing("IDirect3DDevice9_CreateCubeTexture"); }
int w_IDirect3DDevice9_CreateRenderTarget(void *o) { return missing("IDirect3DDevice9_CreateRenderTarget"); }
int w_IDirect3DDevice9_UpdateSurface(void *o) { return missing("IDirect3DDevice9_UpdateSurface"); }
int w_IDirect3DDevice9_UpdateTexture(void *o) { return missing("IDirect3DDevice9_UpdateTexture"); }
int w_IDirect3DDevice9_GetFrontBufferData(void *o) { return missing("IDirect3DDevice9_GetFrontBufferData"); }
int w_IDirect3DDevice9_StretchRect(void *o) { return missing("IDirect3DDevice9_StretchRect"); }
int w_IDirect3DDevice9_ColorFill(void *o) { return missing("IDirect3DDevice9_ColorFill"); }
int w_IDirect3DDevice9_GetMaterial(void *o) { return missing("IDirect3DDevice9_GetMaterial"); }
int w_IDirect3DDevice9_GetLight(void *o) { return missing("IDirect3DDevice9_GetLight"); }
int w_IDirect3DDevice9_GetLightEnable(void *o) { return missing("IDirect3DDevice9_GetLightEnable"); }
int w_IDirect3DDevice9_SetClipPlane(void *o) { return missing("IDirect3DDevice9_SetClipPlane"); }
int w_IDirect3DDevice9_GetClipPlane(void *o) { return missing("IDirect3DDevice9_GetClipPlane"); }
int w_IDirect3DDevice9_CreateStateBlock(void *o) { return missing("IDirect3DDevice9_CreateStateBlock"); }
int w_IDirect3DDevice9_BeginStateBlock(void *o) { return missing("IDirect3DDevice9_BeginStateBlock"); }
int w_IDirect3DDevice9_EndStateBlock(void *o) { return missing("IDirect3DDevice9_EndStateBlock"); }
int w_IDirect3DDevice9_SetClipStatus(void *o) { return missing("IDirect3DDevice9_SetClipStatus"); }
int w_IDirect3DDevice9_GetClipStatus(void *o) { return missing("IDirect3DDevice9_GetClipStatus"); }
int w_IDirect3DDevice9_SetPaletteEntries(void *o) { return missing("IDirect3DDevice9_SetPaletteEntries"); }
int w_IDirect3DDevice9_GetPaletteEntries(void *o) { return missing("IDirect3DDevice9_GetPaletteEntries"); }
int w_IDirect3DDevice9_SetCurrentTexturePalette(void *o) { return missing("IDirect3DDevice9_SetCurrentTexturePalette"); }
int w_IDirect3DDevice9_GetCurrentTexturePalette(void *o) { return missing("IDirect3DDevice9_GetCurrentTexturePalette"); }
int w_IDirect3DDevice9_GetSoftwareVertexProcessing(void *o) { return missing("IDirect3DDevice9_GetSoftwareVertexProcessing"); }
int w_IDirect3DDevice9_SetNPatchMode(void *o) { return missing("IDirect3DDevice9_SetNPatchMode"); }
int w_IDirect3DDevice9_GetNPatchMode(void *o) { return missing("IDirect3DDevice9_GetNPatchMode"); }
int w_IDirect3DDevice9_ProcessVertices(void *o) { return missing("IDirect3DDevice9_ProcessVertices"); }
int w_IDirect3DDevice9_GetVertexDeclaration(void *o) { return missing("IDirect3DDevice9_GetVertexDeclaration"); }
int w_IDirect3DDevice9_GetVertexShader(void *o) { return missing("IDirect3DDevice9_GetVertexShader"); }
int w_IDirect3DDevice9_GetVertexShaderConstantF(void *o) { return missing("IDirect3DDevice9_GetVertexShaderConstantF"); }
int w_IDirect3DDevice9_GetVertexShaderConstantI(void *o) { return missing("IDirect3DDevice9_GetVertexShaderConstantI"); }
int w_IDirect3DDevice9_GetVertexShaderConstantB(void *o) { return missing("IDirect3DDevice9_GetVertexShaderConstantB"); }
int w_IDirect3DDevice9_GetStreamSource(void *o) { return missing("IDirect3DDevice9_GetStreamSource"); }
int w_IDirect3DDevice9_SetStreamSourceFreq(void *o) { return missing("IDirect3DDevice9_SetStreamSourceFreq"); }
int w_IDirect3DDevice9_GetStreamSourceFreq(void *o) { return missing("IDirect3DDevice9_GetStreamSourceFreq"); }
int w_IDirect3DDevice9_GetIndices(void *o) { return missing("IDirect3DDevice9_GetIndices"); }
int w_IDirect3DDevice9_GetPixelShader(void *o) { return missing("IDirect3DDevice9_GetPixelShader"); }
int w_IDirect3DDevice9_GetPixelShaderConstantF(void *o) { return missing("IDirect3DDevice9_GetPixelShaderConstantF"); }
int w_IDirect3DDevice9_GetPixelShaderConstantI(void *o) { return missing("IDirect3DDevice9_GetPixelShaderConstantI"); }
int w_IDirect3DDevice9_GetPixelShaderConstantB(void *o) { return missing("IDirect3DDevice9_GetPixelShaderConstantB"); }
int w_IDirect3DDevice9_DrawRectPatch(void *o) { return missing("IDirect3DDevice9_DrawRectPatch"); }
int w_IDirect3DDevice9_DrawTriPatch(void *o) { return missing("IDirect3DDevice9_DrawTriPatch"); }
int w_IDirect3DDevice9_DeletePatch(void *o) { return missing("IDirect3DDevice9_DeletePatch"); }
int w_IDirect3DVertexBuffer9_GetDevice(void *o) { return missing("IDirect3DVertexBuffer9_GetDevice"); }
int w_IDirect3DVertexBuffer9_SetPrivateData(void *o) { return missing("IDirect3DVertexBuffer9_SetPrivateData"); }
int w_IDirect3DVertexBuffer9_GetPrivateData(void *o) { return missing("IDirect3DVertexBuffer9_GetPrivateData"); }
int w_IDirect3DVertexBuffer9_FreePrivateData(void *o) { return missing("IDirect3DVertexBuffer9_FreePrivateData"); }
int w_IDirect3DVertexBuffer9_SetPriority(void *o) { return missing("IDirect3DVertexBuffer9_SetPriority"); }
int w_IDirect3DVertexBuffer9_GetPriority(void *o) { return missing("IDirect3DVertexBuffer9_GetPriority"); }
int w_IDirect3DVertexBuffer9_PreLoad(void *o) { return missing("IDirect3DVertexBuffer9_PreLoad"); }
int w_IDirect3DVertexBuffer9_GetType(void *o) { return missing("IDirect3DVertexBuffer9_GetType"); }
int w_IDirect3DIndexBuffer9_GetDevice(void *o) { return missing("IDirect3DIndexBuffer9_GetDevice"); }
int w_IDirect3DIndexBuffer9_SetPrivateData(void *o) { return missing("IDirect3DIndexBuffer9_SetPrivateData"); }
int w_IDirect3DIndexBuffer9_GetPrivateData(void *o) { return missing("IDirect3DIndexBuffer9_GetPrivateData"); }
int w_IDirect3DIndexBuffer9_FreePrivateData(void *o) { return missing("IDirect3DIndexBuffer9_FreePrivateData"); }
int w_IDirect3DIndexBuffer9_SetPriority(void *o) { return missing("IDirect3DIndexBuffer9_SetPriority"); }
int w_IDirect3DIndexBuffer9_GetPriority(void *o) { return missing("IDirect3DIndexBuffer9_GetPriority"); }
int w_IDirect3DIndexBuffer9_PreLoad(void *o) { return missing("IDirect3DIndexBuffer9_PreLoad"); }
int w_IDirect3DIndexBuffer9_GetType(void *o) { return missing("IDirect3DIndexBuffer9_GetType"); }
int w_IDirect3DTexture9_GetDevice(void *o) { return missing("IDirect3DTexture9_GetDevice"); }
int w_IDirect3DTexture9_SetPrivateData(void *o) { return missing("IDirect3DTexture9_SetPrivateData"); }
int w_IDirect3DTexture9_GetPrivateData(void *o) { return missing("IDirect3DTexture9_GetPrivateData"); }
int w_IDirect3DTexture9_FreePrivateData(void *o) { return missing("IDirect3DTexture9_FreePrivateData"); }
int w_IDirect3DTexture9_SetPriority(void *o) { return missing("IDirect3DTexture9_SetPriority"); }
int w_IDirect3DTexture9_GetPriority(void *o) { return missing("IDirect3DTexture9_GetPriority"); }
int w_IDirect3DTexture9_PreLoad(void *o) { return missing("IDirect3DTexture9_PreLoad"); }
int w_IDirect3DTexture9_GetType(void *o) { return missing("IDirect3DTexture9_GetType"); }
int w_IDirect3DTexture9_SetLOD(void *o) { return missing("IDirect3DTexture9_SetLOD"); }
int w_IDirect3DTexture9_GetLOD(void *o) { return missing("IDirect3DTexture9_GetLOD"); }
int w_IDirect3DTexture9_SetAutoGenFilterType(void *o) { return missing("IDirect3DTexture9_SetAutoGenFilterType"); }
int w_IDirect3DTexture9_GetAutoGenFilterType(void *o) { return missing("IDirect3DTexture9_GetAutoGenFilterType"); }
int w_IDirect3DTexture9_GenerateMipSubLevels(void *o) { return missing("IDirect3DTexture9_GenerateMipSubLevels"); }
int w_IDirect3DTexture9_AddDirtyRect(void *o) { return missing("IDirect3DTexture9_AddDirtyRect"); }
int w_IDirect3DSurface9_GetDevice(void *o) { return missing("IDirect3DSurface9_GetDevice"); }
int w_IDirect3DSurface9_SetPrivateData(void *o) { return missing("IDirect3DSurface9_SetPrivateData"); }
int w_IDirect3DSurface9_GetPrivateData(void *o) { return missing("IDirect3DSurface9_GetPrivateData"); }
int w_IDirect3DSurface9_FreePrivateData(void *o) { return missing("IDirect3DSurface9_FreePrivateData"); }
int w_IDirect3DSurface9_SetPriority(void *o) { return missing("IDirect3DSurface9_SetPriority"); }
int w_IDirect3DSurface9_GetPriority(void *o) { return missing("IDirect3DSurface9_GetPriority"); }
int w_IDirect3DSurface9_PreLoad(void *o) { return missing("IDirect3DSurface9_PreLoad"); }
int w_IDirect3DSurface9_GetType(void *o) { return missing("IDirect3DSurface9_GetType"); }
int w_IDirect3DSurface9_GetContainer(void *o) { return missing("IDirect3DSurface9_GetContainer"); }
int w_IDirect3DSurface9_GetDC(void *o) { return missing("IDirect3DSurface9_GetDC"); }
int w_IDirect3DSurface9_ReleaseDC(void *o) { return missing("IDirect3DSurface9_ReleaseDC"); }
int w_IDirect3DVertexDeclaration9_GetDevice(void *o) { return missing("IDirect3DVertexDeclaration9_GetDevice"); }
int w_IDirect3DVertexShader9_GetDevice(void *o) { return missing("IDirect3DVertexShader9_GetDevice"); }
int w_IDirect3DPixelShader9_GetDevice(void *o) { return missing("IDirect3DPixelShader9_GetDevice"); }

static void **device_table(void) {
    static void **table;
    static const char *const names[] = {
    "QueryInterface",
    "AddRef",
    "Release",
    "TestCooperativeLevel",
    "GetAvailableTextureMem",
    "EvictManagedResources",
    "GetDirect3D",
    "GetDeviceCaps",
    "GetDisplayMode",
    "GetCreationParameters",
    "SetCursorProperties",
    "SetCursorPosition",
    "ShowCursor",
    "CreateAdditionalSwapChain",
    "GetSwapChain",
    "GetNumberOfSwapChains",
    "Reset",
    "Present",
    "GetBackBuffer",
    "GetRasterStatus",
    "SetDialogBoxMode",
    "SetGammaRamp",
    "GetGammaRamp",
    "CreateTexture",
    "CreateVolumeTexture",
    "CreateCubeTexture",
    "CreateVertexBuffer",
    "CreateIndexBuffer",
    "CreateRenderTarget",
    "CreateDepthStencilSurface",
    "UpdateSurface",
    "UpdateTexture",
    "GetRenderTargetData",
    "GetFrontBufferData",
    "StretchRect",
    "ColorFill",
    "CreateOffscreenPlainSurface",
    "SetRenderTarget",
    "GetRenderTarget",
    "SetDepthStencilSurface",
    "GetDepthStencilSurface",
    "BeginScene",
    "EndScene",
    "Clear",
    "SetTransform",
    "GetTransform",
    "MultiplyTransform",
    "SetViewport",
    "GetViewport",
    "SetMaterial",
    "GetMaterial",
    "SetLight",
    "GetLight",
    "LightEnable",
    "GetLightEnable",
    "SetClipPlane",
    "GetClipPlane",
    "SetRenderState",
    "GetRenderState",
    "CreateStateBlock",
    "BeginStateBlock",
    "EndStateBlock",
    "SetClipStatus",
    "GetClipStatus",
    "GetTexture",
    "SetTexture",
    "GetTextureStageState",
    "SetTextureStageState",
    "GetSamplerState",
    "SetSamplerState",
    "ValidateDevice",
    "SetPaletteEntries",
    "GetPaletteEntries",
    "SetCurrentTexturePalette",
    "GetCurrentTexturePalette",
    "SetScissorRect",
    "GetScissorRect",
    "SetSoftwareVertexProcessing",
    "GetSoftwareVertexProcessing",
    "SetNPatchMode",
    "GetNPatchMode",
    "DrawPrimitive",
    "DrawIndexedPrimitive",
    "DrawPrimitiveUP",
    "DrawIndexedPrimitiveUP",
    "ProcessVertices",
    "CreateVertexDeclaration",
    "SetVertexDeclaration",
    "GetVertexDeclaration",
    "SetFVF",
    "GetFVF",
    "CreateVertexShader",
    "SetVertexShader",
    "GetVertexShader",
    "SetVertexShaderConstantF",
    "GetVertexShaderConstantF",
    "SetVertexShaderConstantI",
    "GetVertexShaderConstantI",
    "SetVertexShaderConstantB",
    "GetVertexShaderConstantB",
    "SetStreamSource",
    "GetStreamSource",
    "SetStreamSourceFreq",
    "GetStreamSourceFreq",
    "SetIndices",
    "GetIndices",
    "CreatePixelShader",
    "SetPixelShader",
    "GetPixelShader",
    "SetPixelShaderConstantF",
    "GetPixelShaderConstantF",
    "SetPixelShaderConstantI",
    "GetPixelShaderConstantI",
    "SetPixelShaderConstantB",
    "GetPixelShaderConstantB",
    "DrawRectPatch",
    "DrawTriPatch",
    "DeletePatch",
    "CreateQuery",
    };
    if (!table) table = table_of("IDirect3DDevice9", names, 119);
    return table;
}
