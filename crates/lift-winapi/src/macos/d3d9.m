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
//= i32 IDirect3D9_RegisterSoftwareDevice(ptr, ptr)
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
//= i32 IDirect3DDevice9_GetCreationParameters(ptr, ptr)
//= i32 IDirect3DDevice9_SetCursorProperties(ptr, i32, i32, ptr)
//= void IDirect3DDevice9_SetCursorPosition(ptr, i32, i32, i32) = w_IDirect3DDevice9_SetCursorPosition
//= i32 IDirect3DDevice9_ShowCursor(ptr, i32) = w_IDirect3DDevice9_ShowCursor
//= i32 IDirect3DDevice9_CreateAdditionalSwapChain(ptr, ptr, ptr)
//= i32 IDirect3DDevice9_GetSwapChain(ptr, i32, ptr)
//= i32 IDirect3DDevice9_GetNumberOfSwapChains(ptr)
//= i32 IDirect3DDevice9_Reset(ptr, ptr) = w_IDirect3DDevice9_Reset
//= i32 IDirect3DDevice9_Present(ptr, ptr, ptr, i64, ptr) = w_IDirect3DDevice9_Present
//= i32 IDirect3DDevice9_GetBackBuffer(ptr, i32, i32, i32, ptr) = w_IDirect3DDevice9_GetBackBuffer
//= i32 IDirect3DDevice9_GetRasterStatus(ptr, i32, ptr)
//= i32 IDirect3DDevice9_SetDialogBoxMode(ptr, i32) = w_IDirect3DDevice9_SetDialogBoxMode
//= void IDirect3DDevice9_SetGammaRamp(ptr, i32, i32, ptr) = w_IDirect3DDevice9_SetGammaRamp
//= i32 IDirect3DDevice9_GetGammaRamp(ptr, i32, ptr)
//= i32 IDirect3DDevice9_CreateTexture(ptr, i32, i32, i32, i32, i32, i32, ptr, ptr) = w_IDirect3DDevice9_CreateTexture
//= i32 IDirect3DDevice9_CreateVolumeTexture(ptr, i32, i32, i32, i32, i32, i32, i32, ptr, ptr)
//= i32 IDirect3DDevice9_CreateCubeTexture(ptr, i32, i32, i32, i32, i32, ptr, ptr)
//= i32 IDirect3DDevice9_CreateVertexBuffer(ptr, i32, i32, i32, i32, ptr, ptr) = w_IDirect3DDevice9_CreateVertexBuffer
//= i32 IDirect3DDevice9_CreateIndexBuffer(ptr, i32, i32, i32, i32, ptr, ptr) = w_IDirect3DDevice9_CreateIndexBuffer
//= i32 IDirect3DDevice9_CreateRenderTarget(ptr, i32, i32, i32, i32, i32, i32, ptr, ptr)
//= i32 IDirect3DDevice9_CreateDepthStencilSurface(ptr, i32, i32, i32, i32, i32, i32, ptr, ptr) = w_IDirect3DDevice9_CreateDepthStencilSurface
//= i32 IDirect3DDevice9_UpdateSurface(ptr, ptr, ptr, ptr, ptr)
//= i32 IDirect3DDevice9_UpdateTexture(ptr, ptr, ptr)
//= i32 IDirect3DDevice9_GetRenderTargetData(ptr, ptr, ptr) = w_IDirect3DDevice9_GetRenderTargetData
//= i32 IDirect3DDevice9_GetFrontBufferData(ptr, i32, ptr)
//= i32 IDirect3DDevice9_StretchRect(ptr, ptr, ptr, ptr, ptr, i32)
//= i32 IDirect3DDevice9_ColorFill(ptr, ptr, ptr, i32)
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
//= i32 IDirect3DDevice9_GetMaterial(ptr, ptr)
//= i32 IDirect3DDevice9_SetLight(ptr, i32, ptr) = w_IDirect3DDevice9_SetLight
//= i32 IDirect3DDevice9_GetLight(ptr, i32, ptr)
//= i32 IDirect3DDevice9_LightEnable(ptr, i32, i32) = w_IDirect3DDevice9_LightEnable
//= i32 IDirect3DDevice9_GetLightEnable(ptr, i32, ptr)
//= i32 IDirect3DDevice9_SetClipPlane(ptr, i32, ptr)
//= i32 IDirect3DDevice9_GetClipPlane(ptr, i32, ptr)
//= i32 IDirect3DDevice9_SetRenderState(ptr, i32, i32) = w_IDirect3DDevice9_SetRenderState
//= i32 IDirect3DDevice9_GetRenderState(ptr, i32, ptr) = w_IDirect3DDevice9_GetRenderState
//= i32 IDirect3DDevice9_CreateStateBlock(ptr, i32, ptr)
//= i32 IDirect3DDevice9_BeginStateBlock(ptr)
//= i32 IDirect3DDevice9_EndStateBlock(ptr, ptr)
//= i32 IDirect3DDevice9_SetClipStatus(ptr, ptr)
//= i32 IDirect3DDevice9_GetClipStatus(ptr, ptr)
//= i32 IDirect3DDevice9_GetTexture(ptr, i32, ptr) = w_IDirect3DDevice9_GetTexture
//= i32 IDirect3DDevice9_SetTexture(ptr, i32, ptr) = w_IDirect3DDevice9_SetTexture
//= i32 IDirect3DDevice9_GetTextureStageState(ptr, i32, i32, ptr) = w_IDirect3DDevice9_GetTextureStageState
//= i32 IDirect3DDevice9_SetTextureStageState(ptr, i32, i32, i32) = w_IDirect3DDevice9_SetTextureStageState
//= i32 IDirect3DDevice9_GetSamplerState(ptr, i32, i32, ptr) = w_IDirect3DDevice9_GetSamplerState
//= i32 IDirect3DDevice9_SetSamplerState(ptr, i32, i32, i32) = w_IDirect3DDevice9_SetSamplerState
//= i32 IDirect3DDevice9_ValidateDevice(ptr, ptr) = w_IDirect3DDevice9_ValidateDevice
//= i32 IDirect3DDevice9_SetPaletteEntries(ptr, i32, ptr)
//= i32 IDirect3DDevice9_GetPaletteEntries(ptr, i32, ptr)
//= i32 IDirect3DDevice9_SetCurrentTexturePalette(ptr, i32)
//= i32 IDirect3DDevice9_GetCurrentTexturePalette(ptr, ptr)
//= i32 IDirect3DDevice9_SetScissorRect(ptr, ptr) = w_IDirect3DDevice9_SetScissorRect
//= i32 IDirect3DDevice9_GetScissorRect(ptr, ptr) = w_IDirect3DDevice9_GetScissorRect
//= i32 IDirect3DDevice9_SetSoftwareVertexProcessing(ptr, i32) = w_IDirect3DDevice9_SetSoftwareVertexProcessing
//= i32 IDirect3DDevice9_GetSoftwareVertexProcessing(ptr)
//= i32 IDirect3DDevice9_SetNPatchMode(ptr, float)
//= i32 IDirect3DDevice9_GetNPatchMode(ptr)
//= i32 IDirect3DDevice9_DrawPrimitive(ptr, i32, i32, i32) = w_IDirect3DDevice9_DrawPrimitive
//= i32 IDirect3DDevice9_DrawIndexedPrimitive(ptr, i32, i32, i32, i32, i32, i32) = w_IDirect3DDevice9_DrawIndexedPrimitive
//= i32 IDirect3DDevice9_DrawPrimitiveUP(ptr, i32, i32, ptr, i32) = w_IDirect3DDevice9_DrawPrimitiveUP
//= i32 IDirect3DDevice9_DrawIndexedPrimitiveUP(ptr, i32, i32, i32, i32, ptr, i32, ptr, i32) = w_IDirect3DDevice9_DrawIndexedPrimitiveUP
//= i32 IDirect3DDevice9_ProcessVertices(ptr, i32, i32, i32, ptr, ptr, i32)
//= i32 IDirect3DDevice9_CreateVertexDeclaration(ptr, ptr, ptr) = w_IDirect3DDevice9_CreateVertexDeclaration
//= i32 IDirect3DDevice9_SetVertexDeclaration(ptr, ptr) = w_IDirect3DDevice9_SetVertexDeclaration
//= i32 IDirect3DDevice9_GetVertexDeclaration(ptr, ptr)
//= i32 IDirect3DDevice9_SetFVF(ptr, i32) = w_IDirect3DDevice9_SetFVF
//= i32 IDirect3DDevice9_GetFVF(ptr, ptr) = w_IDirect3DDevice9_GetFVF
//= i32 IDirect3DDevice9_CreateVertexShader(ptr, ptr, ptr) = w_IDirect3DDevice9_CreateVertexShader
//= i32 IDirect3DDevice9_SetVertexShader(ptr, ptr) = w_IDirect3DDevice9_SetVertexShader
//= i32 IDirect3DDevice9_GetVertexShader(ptr, ptr)
//= i32 IDirect3DDevice9_SetVertexShaderConstantF(ptr, i32, ptr, i32) = w_IDirect3DDevice9_SetVertexShaderConstantF
//= i32 IDirect3DDevice9_GetVertexShaderConstantF(ptr, i32, ptr, i32)
//= i32 IDirect3DDevice9_SetVertexShaderConstantI(ptr, i32, ptr, i32) = w_IDirect3DDevice9_SetVertexShaderConstantI
//= i32 IDirect3DDevice9_GetVertexShaderConstantI(ptr, i32, ptr, i32)
//= i32 IDirect3DDevice9_SetVertexShaderConstantB(ptr, i32, ptr, i32) = w_IDirect3DDevice9_SetVertexShaderConstantB
//= i32 IDirect3DDevice9_GetVertexShaderConstantB(ptr, i32, ptr, i32)
//= i32 IDirect3DDevice9_SetStreamSource(ptr, i32, ptr, i32, i32) = w_IDirect3DDevice9_SetStreamSource
//= i32 IDirect3DDevice9_GetStreamSource(ptr, i32, ptr, ptr, ptr)
//= i32 IDirect3DDevice9_SetStreamSourceFreq(ptr, i32, i32)
//= i32 IDirect3DDevice9_GetStreamSourceFreq(ptr, i32, ptr)
//= i32 IDirect3DDevice9_SetIndices(ptr, ptr) = w_IDirect3DDevice9_SetIndices
//= i32 IDirect3DDevice9_GetIndices(ptr, ptr)
//= i32 IDirect3DDevice9_CreatePixelShader(ptr, ptr, ptr) = w_IDirect3DDevice9_CreatePixelShader
//= i32 IDirect3DDevice9_SetPixelShader(ptr, ptr) = w_IDirect3DDevice9_SetPixelShader
//= i32 IDirect3DDevice9_GetPixelShader(ptr, ptr)
//= i32 IDirect3DDevice9_SetPixelShaderConstantF(ptr, i32, ptr, i32) = w_IDirect3DDevice9_SetPixelShaderConstantF
//= i32 IDirect3DDevice9_GetPixelShaderConstantF(ptr, i32, ptr, i32)
//= i32 IDirect3DDevice9_SetPixelShaderConstantI(ptr, i32, ptr, i32) = w_IDirect3DDevice9_SetPixelShaderConstantI
//= i32 IDirect3DDevice9_GetPixelShaderConstantI(ptr, i32, ptr, i32)
//= i32 IDirect3DDevice9_SetPixelShaderConstantB(ptr, i32, ptr, i32) = w_IDirect3DDevice9_SetPixelShaderConstantB
//= i32 IDirect3DDevice9_GetPixelShaderConstantB(ptr, i32, ptr, i32)
//= i32 IDirect3DDevice9_DrawRectPatch(ptr, i32, ptr, ptr)
//= i32 IDirect3DDevice9_DrawTriPatch(ptr, i32, ptr, ptr)
//= i32 IDirect3DDevice9_DeletePatch(ptr, i32)
//= i32 IDirect3DDevice9_CreateQuery(ptr, i32, ptr) = w_IDirect3DDevice9_CreateQuery
//= i32 IDirect3DVertexBuffer9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DVertexBuffer9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DVertexBuffer9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DVertexBuffer9_GetDevice(ptr, ptr)
//= i32 IDirect3DVertexBuffer9_SetPrivateData(ptr, ptr, ptr, i32, i32)
//= i32 IDirect3DVertexBuffer9_GetPrivateData(ptr, ptr, ptr, ptr)
//= i32 IDirect3DVertexBuffer9_FreePrivateData(ptr, ptr)
//= i32 IDirect3DVertexBuffer9_SetPriority(ptr, i32)
//= i32 IDirect3DVertexBuffer9_GetPriority(ptr)
//= i32 IDirect3DVertexBuffer9_PreLoad(ptr)
//= i32 IDirect3DVertexBuffer9_GetType(ptr)
//= i32 IDirect3DVertexBuffer9_Lock(ptr, i32, i32, ptr, i32) = w_IDirect3DVertexBuffer9_Lock
//= i32 IDirect3DVertexBuffer9_Unlock(ptr) = w_IDirect3DVertexBuffer9_Unlock
//= i32 IDirect3DVertexBuffer9_GetDesc(ptr, ptr) = w_IDirect3DVertexBuffer9_GetDesc
//= i32 IDirect3DIndexBuffer9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DIndexBuffer9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DIndexBuffer9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DIndexBuffer9_GetDevice(ptr, ptr)
//= i32 IDirect3DIndexBuffer9_SetPrivateData(ptr, ptr, ptr, i32, i32)
//= i32 IDirect3DIndexBuffer9_GetPrivateData(ptr, ptr, ptr, ptr)
//= i32 IDirect3DIndexBuffer9_FreePrivateData(ptr, ptr)
//= i32 IDirect3DIndexBuffer9_SetPriority(ptr, i32)
//= i32 IDirect3DIndexBuffer9_GetPriority(ptr)
//= i32 IDirect3DIndexBuffer9_PreLoad(ptr)
//= i32 IDirect3DIndexBuffer9_GetType(ptr)
//= i32 IDirect3DIndexBuffer9_Lock(ptr, i32, i32, ptr, i32) = w_IDirect3DVertexBuffer9_Lock
//= i32 IDirect3DIndexBuffer9_Unlock(ptr) = w_IDirect3DVertexBuffer9_Unlock
//= i32 IDirect3DIndexBuffer9_GetDesc(ptr, ptr) = w_IDirect3DIndexBuffer9_GetDesc
//= i32 IDirect3DTexture9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DTexture9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DTexture9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DTexture9_GetDevice(ptr, ptr)
//= i32 IDirect3DTexture9_SetPrivateData(ptr, ptr, ptr, i32, i32)
//= i32 IDirect3DTexture9_GetPrivateData(ptr, ptr, ptr, ptr)
//= i32 IDirect3DTexture9_FreePrivateData(ptr, ptr)
//= i32 IDirect3DTexture9_SetPriority(ptr, i32)
//= i32 IDirect3DTexture9_GetPriority(ptr)
//= i32 IDirect3DTexture9_PreLoad(ptr)
//= i32 IDirect3DTexture9_GetType(ptr)
//= i32 IDirect3DTexture9_SetLOD(ptr, i32)
//= i32 IDirect3DTexture9_GetLOD(ptr)
//= i32 IDirect3DTexture9_GetLevelCount(ptr) = w_IDirect3DTexture9_GetLevelCount
//= i32 IDirect3DTexture9_SetAutoGenFilterType(ptr, i32)
//= i32 IDirect3DTexture9_GetAutoGenFilterType(ptr)
//= i32 IDirect3DTexture9_GenerateMipSubLevels(ptr)
//= i32 IDirect3DTexture9_GetLevelDesc(ptr, i32, ptr) = w_IDirect3DTexture9_GetLevelDesc
//= i32 IDirect3DTexture9_GetSurfaceLevel(ptr, i32, ptr) = w_IDirect3DTexture9_GetSurfaceLevel
//= i32 IDirect3DTexture9_LockRect(ptr, i32, ptr, ptr, i32) = w_IDirect3DTexture9_LockRect
//= i32 IDirect3DTexture9_UnlockRect(ptr, i32) = w_IDirect3DTexture9_UnlockRect
//= i32 IDirect3DTexture9_AddDirtyRect(ptr, ptr)
//= i32 IDirect3DSurface9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DSurface9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DSurface9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DSurface9_GetDevice(ptr, ptr)
//= i32 IDirect3DSurface9_SetPrivateData(ptr, ptr, ptr, i32, i32)
//= i32 IDirect3DSurface9_GetPrivateData(ptr, ptr, ptr, ptr)
//= i32 IDirect3DSurface9_FreePrivateData(ptr, ptr)
//= i32 IDirect3DSurface9_SetPriority(ptr, i32)
//= i32 IDirect3DSurface9_GetPriority(ptr)
//= i32 IDirect3DSurface9_PreLoad(ptr)
//= i32 IDirect3DSurface9_GetType(ptr)
//= i32 IDirect3DSurface9_GetContainer(ptr, ptr, ptr)
//= i32 IDirect3DSurface9_GetDesc(ptr, ptr) = w_IDirect3DSurface9_GetDesc
//= i32 IDirect3DSurface9_LockRect(ptr, ptr, ptr, i32) = w_IDirect3DSurface9_LockRect
//= i32 IDirect3DSurface9_UnlockRect(ptr) = w_IDirect3DSurface9_UnlockRect
//= i32 IDirect3DSurface9_GetDC(ptr, ptr)
//= i32 IDirect3DSurface9_ReleaseDC(ptr, i64)
//= i32 IDirect3DVertexDeclaration9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DVertexDeclaration9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DVertexDeclaration9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DVertexDeclaration9_GetDevice(ptr, ptr)
//= i32 IDirect3DVertexDeclaration9_GetDeclaration(ptr, ptr, ptr) = w_IDirect3DVertexDeclaration9_GetDeclaration
//= i32 IDirect3DVertexShader9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DVertexShader9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DVertexShader9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DVertexShader9_GetDevice(ptr, ptr)
//= i32 IDirect3DVertexShader9_GetFunction(ptr, ptr, ptr) = w_IDirect3DVertexShader9_GetFunction
//= i32 IDirect3DPixelShader9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DPixelShader9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DPixelShader9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DPixelShader9_GetDevice(ptr, ptr)
//= i32 IDirect3DPixelShader9_GetFunction(ptr, ptr, ptr) = w_IDirect3DPixelShader9_GetFunction
//= i32 IDirect3DCubeTexture9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DCubeTexture9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DCubeTexture9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DCubeTexture9_GetDevice(ptr, ptr)
//= i32 IDirect3DCubeTexture9_SetPrivateData(ptr, ptr, ptr, i32, i32)
//= i32 IDirect3DCubeTexture9_GetPrivateData(ptr, ptr, ptr, ptr)
//= i32 IDirect3DCubeTexture9_FreePrivateData(ptr, ptr)
//= i32 IDirect3DCubeTexture9_SetPriority(ptr, i32)
//= i32 IDirect3DCubeTexture9_GetPriority(ptr)
//= i32 IDirect3DCubeTexture9_PreLoad(ptr)
//= i32 IDirect3DCubeTexture9_GetType(ptr)
//= i32 IDirect3DCubeTexture9_SetLOD(ptr, i32)
//= i32 IDirect3DCubeTexture9_GetLOD(ptr)
//= i32 IDirect3DCubeTexture9_GetLevelCount(ptr) = w_IDirect3DTexture9_GetLevelCount
//= i32 IDirect3DCubeTexture9_SetAutoGenFilterType(ptr, i32)
//= i32 IDirect3DCubeTexture9_GetAutoGenFilterType(ptr)
//= i32 IDirect3DCubeTexture9_GenerateMipSubLevels(ptr)
//= i32 IDirect3DCubeTexture9_GetLevelDesc(ptr, i32, ptr)
//= i32 IDirect3DCubeTexture9_GetCubeMapSurface(ptr, i32, i32, ptr)
//= i32 IDirect3DCubeTexture9_LockRect(ptr, i32, i32, ptr, ptr, i32)
//= i32 IDirect3DCubeTexture9_UnlockRect(ptr, i32, i32)
//= i32 IDirect3DCubeTexture9_AddDirtyRect(ptr, i32, ptr)
//= i32 IDirect3DVolumeTexture9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DVolumeTexture9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DVolumeTexture9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DVolumeTexture9_GetDevice(ptr, ptr)
//= i32 IDirect3DVolumeTexture9_SetPrivateData(ptr, ptr, ptr, i32, i32)
//= i32 IDirect3DVolumeTexture9_GetPrivateData(ptr, ptr, ptr, ptr)
//= i32 IDirect3DVolumeTexture9_FreePrivateData(ptr, ptr)
//= i32 IDirect3DVolumeTexture9_SetPriority(ptr, i32)
//= i32 IDirect3DVolumeTexture9_GetPriority(ptr)
//= i32 IDirect3DVolumeTexture9_PreLoad(ptr)
//= i32 IDirect3DVolumeTexture9_GetType(ptr)
//= i32 IDirect3DVolumeTexture9_SetLOD(ptr, i32)
//= i32 IDirect3DVolumeTexture9_GetLOD(ptr)
//= i32 IDirect3DVolumeTexture9_GetLevelCount(ptr) = w_IDirect3DTexture9_GetLevelCount
//= i32 IDirect3DVolumeTexture9_SetAutoGenFilterType(ptr, i32)
//= i32 IDirect3DVolumeTexture9_GetAutoGenFilterType(ptr)
//= i32 IDirect3DVolumeTexture9_GenerateMipSubLevels(ptr)
//= i32 IDirect3DVolumeTexture9_GetLevelDesc(ptr, i32, ptr)
//= i32 IDirect3DVolumeTexture9_GetVolumeLevel(ptr, i32, ptr)
//= i32 IDirect3DVolumeTexture9_LockBox(ptr, i32, ptr, ptr, i32)
//= i32 IDirect3DVolumeTexture9_UnlockBox(ptr, i32)
//= i32 IDirect3DVolumeTexture9_AddDirtyBox(ptr, ptr)
//= i32 IDirect3DStateBlock9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DStateBlock9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DStateBlock9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DStateBlock9_GetDevice(ptr, ptr)
//= i32 IDirect3DStateBlock9_Capture(ptr)
//= i32 IDirect3DStateBlock9_Apply(ptr)
//= i32 IDirect3DQuery9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DQuery9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DQuery9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DQuery9_GetDevice(ptr, ptr)
//= i32 IDirect3DQuery9_GetType(ptr)
//= i32 IDirect3DQuery9_GetDataSize(ptr)
//= i32 IDirect3DQuery9_Issue(ptr, i32)
//= i32 IDirect3DQuery9_GetData(ptr, ptr, i32, i32)
//= i32 IDirect3DVolume9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DVolume9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DVolume9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DVolume9_GetDevice(ptr, ptr)
//= i32 IDirect3DVolume9_SetPrivateData(ptr, ptr, ptr, i32, i32)
//= i32 IDirect3DVolume9_GetPrivateData(ptr, ptr, ptr, ptr)
//= i32 IDirect3DVolume9_FreePrivateData(ptr, ptr)
//= i32 IDirect3DVolume9_GetContainer(ptr, ptr, ptr)
//= i32 IDirect3DVolume9_GetDesc(ptr, ptr)
//= i32 IDirect3DVolume9_LockBox(ptr, ptr, ptr, i32)
//= i32 IDirect3DVolume9_UnlockBox(ptr)
//= i32 IDirect3DSwapChain9_QueryInterface(ptr, ptr, ptr) = w_d3d9_QueryInterface
//= i32 IDirect3DSwapChain9_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3DSwapChain9_Release(ptr) = w_d3d9_Release
//= i32 IDirect3DSwapChain9_Present(ptr, ptr, ptr, i64, ptr, i32)
//= i32 IDirect3DSwapChain9_GetFrontBufferData(ptr, ptr)
//= i32 IDirect3DSwapChain9_GetBackBuffer(ptr, i32, i32, ptr)
//= i32 IDirect3DSwapChain9_GetRasterStatus(ptr, ptr)
//= i32 IDirect3DSwapChain9_GetDisplayMode(ptr, ptr)
//= i32 IDirect3DSwapChain9_GetDevice(ptr, ptr)
//= i32 IDirect3DSwapChain9_GetPresentParameters(ptr, ptr)

enum { FACTORY = 1, DEVICE, BUFFER, TEXTURE, SURFACE, DECLARATION, VSHADER, PSHADER, STATEBLOCK, QUERY, SWAPCHAIN, VOLUME_LEVEL };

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

enum { FLAT, CUBE, VOLUME };
struct surface;
struct texture {
    struct object o;
    int width, height, levels, depth, shape;
    uint32_t format, usage, lod;
    // The memory of each level of each face; what is drawn to has none.
    uint8_t *bytes[6 * 16];
    bool changed;
    // What is drawn to or uploaded, and what is sampled, if that differs.
    id<MTLTexture> gpu, sampled;
    struct surface *level[6 * 16];
};

// A level of a texture, memory of its own, or what is drawn to.
struct surface {
    struct object o;
    struct texture *texture;
    int level, face, width, height;
    uint32_t format, usage;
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
    // The samplers it reads. Before shader model 2 a shader does not say what
    // shape of texture each has, so there is a function for each that is met.
    uint32_t samplers, shapes;
    bool untyped;
    NSMutableDictionary *variants;
};

struct present {
    uint32_t width, height, format, count, samples, quality, swap;
    handle window;
    int32_t windowed, depth_stencil;
    uint32_t depth_format, flags, refresh, interval;
};

struct stream { struct buffer *buffer; uint32_t offset, stride, frequency; };

// Everything that a state block can keep.
struct state {
    uint32_t states[256];
    uint32_t stage[8][33];
    uint32_t sampler[16][14];
    matrix world, view, projection, texture_matrix[8];
    matrix blended[255];   // world matrices 1 and up, for vertex blending
    struct { uint32_t x, y, width, height; float near, far; } viewport;
    rect scissor;
    float material[17];
    // D3DLIGHT9 as it was given, and whether each is on.
    struct light { uint32_t type; float diffuse[4], specular[4], ambient[4], position[3], direction[3], range, falloff, attenuation[3], theta, phi; } lights[32];
    bool lit[32];
    uint32_t fvf;
    float clip[6][4];
    uint32_t clip_status[2];
    float vs_constants[256][4], ps_constants[224][4];
    int vs_integers[16][4], ps_integers[16][4], vs_booleans[16], ps_booleans[16];
    // Objects come last: they are counted, not copied.
    struct texture *textures[16];
    struct buffer *buffers[16], *indices;
    struct declaration *declaration;
    struct shader *vs, *ps;
};
#define OBJECTS_AT offsetof(struct state, textures)
#define OBJECTS ((sizeof(struct state) - OBJECTS_AT) / sizeof(void *))

struct stateblock {
    struct object o;
    struct state values;
    // Which bytes and streams it sets.
    uint8_t set[sizeof(struct state)];
    uint32_t streams[16][3];
    bool stream_set[16];
};

struct device {
    struct object o;
    struct object *factory;
    struct present present;
    handle window;
    id<MTLDevice> gpu;
    id<MTLCommandQueue> queue;
    id<MTLCommandBuffer> commands;
    id<MTLRenderCommandEncoder> pass;
    CAMetalLayer *layer;
    struct surface *back, *depth_surface;
    // Where drawing goes.
    struct surface *color[4], *depth;
    // What the next pass does to what is there.
    bool clear_color, clear_depth, clear_stencil;
    MTLClearColor cleared;
    float z;
    uint32_t stencil;

    struct state s;
    struct stream streams[16];
    struct stateblock *recording;
    // Attributes that the vertices give as whole numbers, and by what Metal's
    // fractions of them are multiplied to get those back.
    float scale[17];
    NSMutableDictionary *pipelines, *depths, *samplers, *fixed;
    // The palettes that were set, by their numbers, and which counts.
    NSMutableDictionary *palettes;
    uint32_t palette;
    struct swapchain *chain;
    struct device *next;
};
// The device's own, or one that was added for another window, with a picture of
// its own to draw to.
struct swapchain { struct object o; struct device *device; struct surface *back; struct present present; };
struct query { struct object o; uint32_t type; };

// The device that objects were last made by, which is what they are asked for.
static struct device *current_device;

// Set by a 32-bit program's Direct3DCreate9.
static bool nine;
static void **table_of(const char *interface, const char *const *names, int count) {
#ifdef BL32
    // Version 8 gives objects their tables itself. Those of version 9 hold
    // addresses of the guest.
    if (!nine) return NULL;
    uint32_t *narrow = calloc(count, 4);
    for (int i = 0; i < count; i++) {
        char name[128];
        snprintf(name, sizeof name, "%s_%s", interface, names[i]);
        narrow[i] = bl_named(name);
        if (!narrow[i]) fprintf(stderr, "d3d9: no entry for %s\n", name);
    }
    return H(bl_guest(narrow));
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
static void end_pass(struct device *);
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

enum { R8G8B8 = 20, A8R8G8B8 = 21, X8R8G8B8 = 22, R5G6B5 = 23, X1R5G5B5 = 24, A1R5G5B5 = 25, A4R4G4B4 = 26, A8 = 28,
       A8B8G8R8 = 32, X8B8G8R8 = 33, G16R16 = 34, A2R10G10B10 = 35, A16B16G16R16 = 36, L8 = 50, A8L8 = 51, V8U8 = 60,
       Q8W8V8U8 = 63, D32 = 71, D15S1 = 73, D24S8 = 75, D24X8 = 77, D24X4S4 = 79, D16 = 80, L16 = 81, D32F = 82, D24FS8 = 83,
       INDEX16 = 101, INDEX32 = 102, R16F = 111, G16R16F = 112, A16B16G16R16F = 113, R32F = 114, G32R32F = 115,
       A32B32G32R32F = 116, DXT1 = 0x31545844, DXT2 = 0x32545844, DXT3 = 0x33545844, DXT4 = 0x34545844, DXT5 = 0x35545844 };

static bool blocks(uint32_t f) { return f == DXT1 || f == DXT2 || f == DXT3 || f == DXT4 || f == DXT5; }
static bool is_depth(uint32_t f) { return (f >= D32 && f <= D16 && f != 72 && f != 74 && f != 76 && f != 78) || f == D32F || f == D24FS8; }
// The bytes of a pixel, or 0 for what is compressed or unknown.
static int bytes_per(uint32_t f) {
    switch (f) {
    case A8: case L8: return 1;
    case R5G6B5: case X1R5G5B5: case A1R5G5B5: case A4R4G4B4: case A8L8: case V8U8: case L16: case R16F: return 2;
    case R8G8B8: return 3;
    case A8R8G8B8: case X8R8G8B8: case A8B8G8R8: case X8B8G8R8: case G16R16: case A2R10G10B10: case Q8W8V8U8: case G16R16F: case R32F: return 4;
    case A16B16G16R16: case A16B16G16R16F: case G32R32F: return 8;
    case A32B32G32R32F: return 16;
    default: return 0;
    }
}
// Bytes of a row (of blocks, if compressed) and the number of rows.
static int pitch_of(uint32_t f, int width) {
    if (blocks(f)) return (width + 3) / 4 * (f == DXT1 ? 8 : 16);
    return width * bytes_per(f);
}
static int rows_of(uint32_t f, int height) { return blocks(f) ? (height + 3) / 4 : height; }
static bool known_format(uint32_t f) { return bytes_per(f) || blocks(f); }
// Whether uploading converts to 8 bits a channel, blue first.
static bool converted(uint32_t f) {
    return f == R5G6B5 || f == X8R8G8B8 || f == X1R5G5B5 || f == A1R5G5B5 || f == A4R4G4B4 || f == R8G8B8;
}
static MTLPixelFormat metal_format(uint32_t f) {
    switch (f) {
    case A8: return MTLPixelFormatA8Unorm;
    case L8: return MTLPixelFormatR8Unorm;
    case L16: return MTLPixelFormatR16Unorm;
    case A8L8: return MTLPixelFormatRG8Unorm;
    case V8U8: return MTLPixelFormatRG8Snorm;
    case Q8W8V8U8: return MTLPixelFormatRGBA8Snorm;
    case A8B8G8R8: case X8B8G8R8: return MTLPixelFormatRGBA8Unorm;
    case G16R16: return MTLPixelFormatRG16Unorm;
    case A2R10G10B10: return MTLPixelFormatBGR10A2Unorm;
    case A16B16G16R16: return MTLPixelFormatRGBA16Unorm;
    case R16F: return MTLPixelFormatR16Float;
    case G16R16F: return MTLPixelFormatRG16Float;
    case A16B16G16R16F: return MTLPixelFormatRGBA16Float;
    case R32F: return MTLPixelFormatR32Float;
    case G32R32F: return MTLPixelFormatRG32Float;
    case A32B32G32R32F: return MTLPixelFormatRGBA32Float;
    case DXT1: return MTLPixelFormatBC1_RGBA;
    case DXT2: case DXT3: return MTLPixelFormatBC2_RGBA;
    case DXT4: case DXT5: return MTLPixelFormatBC3_RGBA;
    default: return is_depth(f) ? MTLPixelFormatDepth32Float_Stencil8 : MTLPixelFormatBGRA8Unorm;
    }
}
// How a texture of a format is read, if not as it is.
static bool swizzle_of(uint32_t f, MTLTextureSwizzleChannels *to) {
    MTLTextureSwizzle r = MTLTextureSwizzleRed, g = MTLTextureSwizzleGreen, b = MTLTextureSwizzleBlue, one = MTLTextureSwizzleOne;
    if (f == L8 || f == L16) *to = MTLTextureSwizzleChannelsMake(r, r, r, one);
    else if (f == A8L8) *to = MTLTextureSwizzleChannelsMake(r, r, r, g);
    else if (f == X8R8G8B8 || f == X8B8G8R8 || f == R5G6B5 || f == X1R5G5B5 || f == R8G8B8) *to = MTLTextureSwizzleChannelsMake(r, g, b, one);
    else if (f == R16F || f == R32F) *to = MTLTextureSwizzleChannelsMake(r, one, one, one);
    else if (f == G16R16 || f == G16R16F || f == G32R32F || f == V8U8) *to = MTLTextureSwizzleChannelsMake(r, g, one, one);
    else return false;
    return true;
}

// ---- Textures and surfaces -------------------------------------------------

int w_IDirect3DTexture9_GetLevelCount(struct texture *t) { return t->levels; }
static int level_size(int size, int level) { return size >> level ?: 1; }
static int slot_of(int face, int level) { return face * 16 + level; }
// Format, Type, Usage, Pool, MultiSampleType, Quality, Width, Height
static void describe(uint32_t *to, uint32_t format, uint32_t type, uint32_t usage, int width, int height) {
    memcpy(to, (uint32_t[]){format, type, usage, usage & 3 ? 0 : 1, 0, 0, width, height}, 32);
}
int w_IDirect3DTexture9_GetLevelDesc(struct texture *t, uint32_t level, uint32_t *to) {
    if (level >= t->levels) return INVALIDCALL;
    describe(to, t->format, 1, t->usage, level_size(t->width, level), level_size(t->height, level));
    return 0;
}
struct locked { int pitch; void *bits; };
struct locked_box { int pitch, slice; void *bits; };
static void lock(uint8_t *bytes, uint32_t format, int width, struct locked *to, const rect *part) {
    to->pitch = pitch_of(format, width);
    int x = part ? part->left : 0, y = part ? part->top : 0;
    to->bits = bytes + rows_of(format, y) * to->pitch + pitch_of(format, x);
}
int w_IDirect3DTexture9_LockRect(struct texture *t, uint32_t level, struct locked *to, const rect *part, uint32_t flags) {
    if (level >= t->levels || !t->bytes[level]) return INVALIDCALL;
    lock(t->bytes[level], t->format, level_size(t->width, level), to, part);
    return 0;
}
int w_IDirect3DTexture9_UnlockRect(struct texture *t, uint32_t level) {
    t->changed = true;
    return 0;
}
int w_IDirect3DCubeTexture9_LockRect(struct texture *t, uint32_t face, uint32_t level, struct locked *to, const rect *part, uint32_t flags) {
    if (face >= 6 || level >= t->levels || !t->bytes[slot_of(face, level)]) return INVALIDCALL;
    lock(t->bytes[slot_of(face, level)], t->format, level_size(t->width, level), to, part);
    return 0;
}
int w_IDirect3DCubeTexture9_UnlockRect(struct texture *t, uint32_t face, uint32_t level) {
    t->changed = true;
    return 0;
}
// left, top, right, bottom, front, back
int w_IDirect3DVolumeTexture9_LockBox(struct texture *t, uint32_t level, struct locked_box *to, const uint32_t *part, uint32_t flags) {
    if (level >= t->levels) return INVALIDCALL;
    int width = level_size(t->width, level), height = level_size(t->height, level);
    to->pitch = pitch_of(t->format, width), to->slice = to->pitch * rows_of(t->format, height);
    to->bits = t->bytes[level];
    if (part) to->bits = t->bytes[level] + (size_t)part[4] * to->slice + rows_of(t->format, part[1]) * to->pitch + pitch_of(t->format, part[0]);
    return 0;
}
int w_IDirect3DVolumeTexture9_UnlockBox(struct texture *t, uint32_t level) {
    t->changed = true;
    return 0;
}
int w_IDirect3DVolumeTexture9_GetLevelDesc(struct texture *t, uint32_t level, uint32_t *to) {
    if (level >= t->levels) return INVALIDCALL;
    memcpy(to, (uint32_t[]){t->format, 2, t->usage, 1, level_size(t->width, level), level_size(t->height, level), level_size(t->depth, level)}, 28);
    return 0;
}
int w_IDirect3DCubeTexture9_GetLevelDesc(struct texture *t, uint32_t level, uint32_t *to) { return w_IDirect3DTexture9_GetLevelDesc(t, level, to); }

static struct surface *level_of(struct texture *t, int face, int level) {
    int at = slot_of(face, level);
    if (!t->level[at]) {
        struct surface *s = surface_new(level_size(t->width, level), level_size(t->height, level), t->format);
        s->texture = t, s->level = level, s->face = face, s->usage = t->usage;
        // A level holds its texture for as long as it lives.
        t->o.refs++;
        t->level[at] = s;
        return s;
    }
    t->level[at]->o.refs++;
    return t->level[at];
}
int w_IDirect3DTexture9_GetSurfaceLevel(struct texture *t, uint32_t level, struct surface **to) {
    if (level >= t->levels) return INVALIDCALL;
    *to = level_of(t, 0, level);
    return 0;
}
int w_IDirect3DCubeTexture9_GetCubeMapSurface(struct texture *t, uint32_t face, uint32_t level, struct surface **to) {
    if (face >= 6 || level >= t->levels) return INVALIDCALL;
    *to = level_of(t, face, level);
    return 0;
}
int w_IDirect3DSurface9_GetDesc(struct surface *s, uint32_t *to) {
    describe(to, s->format, 1, s->usage, s->width, s->height);
    return 0;
}
static uint8_t *bytes_of(struct surface *s) { return s->texture ? s->texture->bytes[slot_of(s->face, s->level)] : s->bytes; }
int w_IDirect3DSurface9_LockRect(struct surface *s, struct locked *to, const rect *part, uint32_t flags) {
    uint8_t *bytes = bytes_of(s);
    if (!bytes) return INVALIDCALL;
    lock(bytes, s->format, s->width, to, part);
    return 0;
}
int w_IDirect3DSurface9_UnlockRect(struct surface *s) {
    if (s->texture) s->texture->changed = true;
    return 0;
}

// Pixels of a format as Metal is given them: converted, or NULL if as they are.
static uint32_t *convert(uint32_t format, const uint8_t *from, int w, int h) {
    if (!converted(format)) return NULL;
    uint32_t *to = malloc((size_t)w * h * 4 ?: 4);
    for (int i = 0; i < w * h; i++) {
        if (format == X8R8G8B8) to[i] = ((const uint32_t *)from)[i] | 0xff000000;
        else if (format == R8G8B8) {
            const uint8_t *p = from + 3 * i;
            to[i] = 0xff000000 | p[2] << 16 | p[1] << 8 | p[0];
        } else if (format == A4R4G4B4) {
            uint32_t p = ((const uint16_t *)from)[i];
            to[i] = (p >> 12) * 0x11u << 24 | (p >> 8 & 15) * 0x11u << 16 | (p >> 4 & 15) * 0x11u << 8 | (p & 15) * 0x11u;
        } else if (format != R5G6B5) {
            uint32_t p = ((const uint16_t *)from)[i], r = p >> 10 & 31, g = p >> 5 & 31, b = p & 31;
            to[i] = (format == X1R5G5B5 || p >> 15 ? 0xff000000 : 0) | (r * 255 / 31) << 16 | (g * 255 / 31) << 8 | b * 255 / 31;
        } else {
            uint32_t p = ((const uint16_t *)from)[i], r = p >> 11, g = p >> 5 & 63, b = p & 31;
            to[i] = 0xff000000 | (r * 255 / 31) << 16 | (g * 255 / 63) << 8 | b * 255 / 31;
        }
    }
    return to;
}

static id<MTLTexture> new_texture(struct device *d, struct texture *t) {
    MTLTextureDescriptor *desc = [[MTLTextureDescriptor new] autorelease];
    desc.textureType = t->shape == CUBE ? MTLTextureTypeCube : t->shape == VOLUME ? MTLTextureType3D : MTLTextureType2D;
    desc.pixelFormat = metal_format(t->format);
    desc.width = t->width, desc.height = t->height, desc.depth = t->shape == VOLUME ? t->depth : 1;
    desc.mipmapLevelCount = t->levels;
    MTLTextureSwizzleChannels swizzle;
    if (t->usage & 3) {
        desc.usage = MTLTextureUsageRenderTarget | MTLTextureUsageShaderRead | MTLTextureUsagePixelFormatView;
        desc.storageMode = MTLStorageModePrivate;
    } else if (swizzle_of(t->format, &swizzle)) {
        desc.swizzle = swizzle;
    }
    return [d->gpu newTextureWithDescriptor:desc];
}

// What is drawn to, made when it is first needed.
static id<MTLTexture> target_of(struct device *d, struct surface *s) {
    struct texture *t = s->texture;
    if (t) {
        if (!t->gpu) t->gpu = new_texture(d, t);
        return t->gpu;
    }
    if (!s->target) {
        MTLTextureDescriptor *desc = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:metal_format(s->format)
            width:s->width height:s->height mipmapped:NO];
        desc.usage = MTLTextureUsageRenderTarget | MTLTextureUsageShaderRead;
        desc.storageMode = MTLStorageModePrivate;
        s->target = [d->gpu newTextureWithDescriptor:desc];
    }
    return s->target;
}

// What the GPU samples, brought up to date.
static id<MTLTexture> upload(struct device *d, struct texture *t) {
    if (t->usage & 3) {
        if (!t->gpu) t->gpu = new_texture(d, t);
        // What has no alpha is read with one of 1, but cannot be drawn to so.
        MTLTextureSwizzleChannels swizzle;
        if (!swizzle_of(t->format, &swizzle)) return t->gpu;
        if (!t->sampled)
            t->sampled = [t->gpu newTextureViewWithPixelFormat:t->gpu.pixelFormat textureType:t->gpu.textureType
                levels:NSMakeRange(0, t->levels) slices:NSMakeRange(0, t->shape == CUBE ? 6 : 1) swizzle:swizzle];
        return t->sampled;
    }
    if (t->gpu && !t->changed) return t->gpu;
    // A new one: what is already drawn keeps the old.
    [t->gpu release];
    t->gpu = new_texture(d, t);
    int faces = t->shape == CUBE ? 6 : 1;
    for (int f = 0; f < faces; f++)
        for (int l = 0; l < t->levels; l++) {
            int w = level_size(t->width, l), h = level_size(t->height, l), deep = t->shape == VOLUME ? level_size(t->depth, l) : 1;
            int pitch = pitch_of(t->format, w), slice = pitch * rows_of(t->format, h);
            for (int z = 0; z < deep; z++) {
                const uint8_t *from = t->bytes[slot_of(f, l)] + (size_t)z * slice;
                uint32_t *made = convert(t->format, from, w, h);
                MTLRegion region = MTLRegionMake3D(0, 0, z, w, h, 1);
                [t->gpu replaceRegion:region mipmapLevel:l slice:f withBytes:made ? (const uint8_t *)made : from
                          bytesPerRow:made ? w * 4 : pitch bytesPerImage:t->shape == VOLUME ? (made ? w * 4 * h : slice) : 0];
                free(made);
            }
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

// What every fragment does last: the alpha test, then fog. s[0] is the value
// and comparison of the test, the kind of fog and whether it is measured by w;
// s[1] the colour of the fog; s[2] its start, end and density.
#define FINISH \
    "static bool alpha_passes(float a, constant float4 *s) {\n" \
    "  int f = int(s[0].y); float v = rint(a * 255), r = s[0].x;\n" \
    "  return f == 8 || (f == 2 && v < r) || (f == 3 && v == r) || (f == 4 && v <= r) || (f == 5 && v > r) || (f == 6 && v != r) || (f == 7 && v >= r);\n}\n" \
    "static float4 finish(float4 c, F in, constant float4 *s) {\n" \
    "  if (!alpha_passes(c.a, s)) discard_fragment();\n" \
    "  int m = int(s[0].z);\n" \
    "  if (!m) return c;\n" \
    "  float d = s[0].w != 0 ? 1 / in.position.w : in.position.z;\n" \
    "  float f = m == 4 ? in.fog : m == 1 ? exp(-s[2].z * d) : m == 2 ? exp(-pow(s[2].z * d, 2)) : (s[2].y - d) / (s[2].y - s[2].x);\n" \
    "  c.rgb = mix(s[1].rgb, c.rgb, saturate(f));\n" \
    "  return c;\n}\n"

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
    int major, minor;
    NSMutableString *body, *locals;
    // Named by `dcl`: input and output registers.
    NSString *inputs[32], *outputs[32];
    uint32_t used_inputs, samplers, shapes, outputs_color;
    bool depth_out;
    bool defined[256], defined_i[16], defined_b[16];
    // Where each subroutine begins.
    const uint32_t *labels[16], *end;
    int loops, calls, held_count;
    // The register that a paired instruction still reads the old value of.
    NSString *held, *held_as;
};

static int register_type(uint32_t t) { return (t >> 28 & 7) | (t >> 8 & 0x18); }

static NSString *swizzled(NSString *r, uint32_t t) {
    int swizzle = t >> 16 & 0xff;
    if (swizzle == 0xe4) return r;
    char s[5] = {0};
    for (int i = 0; i < 4; i++) s[i] = "xyzw"[swizzle >> 2 * i & 3];
    return [NSString stringWithFormat:@"%@.%s", r, s];
}

static NSString *source(struct translation *x, uint32_t t, uint32_t relative) {
    int type = register_type(t), n = t & 0x7ff;
    NSString *r = nil, *index = nil;
    if (t & 0x2000)
        index = x->major >= 2 && register_type(relative) == 15 ? @"aL"
            : [NSString stringWithFormat:@"a0.%c", "xyzw"[x->major < 2 ? 0 : relative >> 16 & 3]];
    // Only constants can be indexed here.
    if (index && type != 2) {
        x->failed = true;
        ONCE("a shader indexes registers of type %d\n", type);
    }
    switch (type) {
    case 0: r = [NSString stringWithFormat:@"r%d", n]; break;
    case 1:
        if (x->pixel && x->major < 3) r = n ? @"in.color1" : @"in.color0";
        else r = x->inputs[n & 31];
        break;
    case 2:
        if (index) {
            r = [NSString stringWithFormat:@"c[clamp(%d + %@, 0, %d)]", n, index, x->pixel ? 223 : 255];
            // Those that the shader defines are not among the ones set.
            for (int k = 0; k < 256; k++)
                if (x->defined[k]) r = [NSString stringWithFormat:@"(%d + %@ == %d ? k%d : %@)", n, index, k, k, r];
        } else if (x->defined[n & 255]) r = [NSString stringWithFormat:@"k%d", n];
        else r = [NSString stringWithFormat:@"c[%d]", n];
        break;
    case 3:
        if (!x->pixel) r = @"float4(a0)";
        else r = [NSString stringWithFormat:x->major < 2 ? @"t%d" : @"in.t%d", n & 7];
        break;
    case 7: r = x->defined_i[n & 15] ? [NSString stringWithFormat:@"ki%d", n] : [NSString stringWithFormat:@"ci[%d]", n & 15]; break;
    case 14: r = x->defined_b[n & 15] ? [NSString stringWithFormat:@"kb%d", n] : [NSString stringWithFormat:@"cb[%d]", n & 15]; break;
    case 15: r = @"float4(aL)"; break;
    case 17: r = n ? @"float4(front ? 1 : -1)" : @"float4(in.position.xy - 0.5, 0, 0)"; break;
    default: break;
    }
    if (!r) {
        x->failed = true;
        ONCE("a shader reads a register of type %d\n", type);
        return @"float4(0)";
    }
    if (x->held && [r isEqualToString:x->held]) r = x->held_as;
    if (type == 7 || type == 14) {
        if (type == 14 && (t >> 24 & 15) == 13) return [NSString stringWithFormat:@"(!%@)", r];
        return type == 14 ? r : swizzled(r, t);
    }
    r = swizzled(r, t);
    switch (t >> 24 & 15) {
    case 0: return r;
    case 1: return [NSString stringWithFormat:@"(-%@)", r];
    case 2: return [NSString stringWithFormat:@"(%@ - 0.5)", r];
    case 3: return [NSString stringWithFormat:@"(0.5 - %@)", r];
    case 4: return [NSString stringWithFormat:@"(2 * %@ - 1)", r];
    case 5: return [NSString stringWithFormat:@"(1 - 2 * %@)", r];
    case 6: return [NSString stringWithFormat:@"(1 - %@)", r];
    case 7: return [NSString stringWithFormat:@"(2 * %@)", r];
    case 8: return [NSString stringWithFormat:@"(-2 * %@)", r];
    case 9: return [NSString stringWithFormat:@"(%@ / float4(%@).z)", r, r];
    case 10: return [NSString stringWithFormat:@"(%@ / float4(%@).w)", r, r];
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
    case 3: return x->pixel ? [NSString stringWithFormat:@"t%d", n & 7] : @"a0f";
    case 4: return n == 0 ? @"out.position" : n == 1 ? @"out.fog" : @"out.size";
    case 5: return n ? @"out.color1" : @"out.color0";
    case 6:
        if (x->major >= 3) return x->outputs[n & 31] ?: @"trash";
        return [NSString stringWithFormat:@"out.t%d", n & 7];
    case 8:
        x->outputs_color |= 1u << (n & 3);
        return [NSString stringWithFormat:@"o.c%d", n & 3];
    case 9: x->depth_out = true; return @"o.depth";
    }
    x->failed = true;
    ONCE("a shader writes a register of type %d\n", type);
    return @"trash";
}

static void assign(struct translation *x, uint32_t dest, NSString *value) {
    NSString *d = destination(x, dest);
    int shift = (int)(dest >> 24 & 15);
    if (shift > 7) shift -= 16;
    if (shift) value = [NSString stringWithFormat:@"(%g * float4(%@))", ldexp(1, shift), value];
    if (dest >> 20 & 1) value = [NSString stringWithFormat:@"saturate(float4(%@))", value];
    if ([d isEqualToString:@"out.fog"] || [d isEqualToString:@"out.size"] || [d isEqualToString:@"o.depth"]) {
        [x->body appendFormat:@"  %@ = float4(%@).x;\n", d, value];
        return;
    }
    char mask[5] = {0};
    int n = 0;
    for (int i = 0; i < 4; i++)
        if (dest >> (16 + i) & 1) mask[n++] = "xyzw"[i];
    // Scalars go to every lane of the mask.
    [x->body appendFormat:@"  { float4 v = float4(%@); %@.%s = v.%s; }\n", value, d, mask, mask];
}

// Coordinates for a sampler, of as many parts as its texture takes.
static NSString *sampled(struct translation *x, int n, NSString *at, NSString *extra) {
    x->samplers |= 1u << n;
    int shape = x->shapes >> 2 * n & 3;
    return [NSString stringWithFormat:@"tex%d.sample(smp%d, float4(%@).%s%@)", n, n, at, shape ? "xyz" : "xy", extra];
}

static const char *const comparisons[] = {"==", ">", "==", ">=", "<", "!=", "<=", "=="};

// Translate from `p` to the end, or to the return of a subroutine.
static bool translate_from(struct translation *x, const uint32_t *p) {
    const uint32_t *end = x->end;
    float rows_unused;
    (void)rows_unused;
    while (p < end && *p != 0xffff) {
        uint32_t head = *p++, op = head & 0xffff, controls = head >> 16 & 0xff;
        if (op == 0xfffe) {
            p += head >> 16 & 0x7fff;
            continue;
        }
        if (op == 0xfffd) continue;   // phase
        // Model 1 does not say how long instructions are.
        int length = head >> 24 & 15;
        if (x->major < 2) {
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
            if (type == 10) {
                x->samplers |= 1u << (n & 15);
                uint32_t kind = usage >> 27 & 15, shape = kind == 3 ? CUBE : kind == 4 ? VOLUME : FLAT;
                x->shapes = (x->shapes & ~(3u << 2 * (n & 15))) | shape << 2 * (n & 15);
            } else if (!x->pixel && type == 1) {
                int at = attribute_of(usage & 31, usage >> 16 & 15);
                if (at < 0) {
                    ONCE("a vertex shader reads usage %d\n", usage & 31);
                    return false;
                }
                x->used_inputs |= 1u << at;
                x->inputs[n & 31] = [NSString stringWithFormat:@"vin.a%d_", at];
            } else if (x->major >= 3 && type != 17) {
                NSString *name = varying_of(usage & 31, usage >> 16 & 15);
                if (!name) continue;
                if (x->pixel) x->inputs[n & 31] = [@"in." stringByAppendingString:name];
                else x->outputs[n & 31] = [@"out." stringByAppendingString:name];
            }
            continue;
        }
        if (op == 81) {   // def
            int n = a[0] & 0x7ff;
            x->defined[n & 255] = true;
            [x->locals appendFormat:@"  const float4 k%d = as_type<float4>(uint4(%uu, %uu, %uu, %uu));\n", n, a[1], a[2], a[3], a[4]];
            continue;
        }
        if (op == 48) {   // defi
            int n = a[0] & 15;
            x->defined_i[n] = true;
            [x->locals appendFormat:@"  const int4 ki%d = int4(%d, %d, %d, %d);\n", n, a[1], a[2], a[3], a[4]];
            continue;
        }
        if (op == 47) {   // defb
            int n = a[0] & 15;
            x->defined_b[n] = true;
            [x->locals appendFormat:@"  const bool kb%d = %s;\n", n, a[1] ? "true" : "false"];
            continue;
        }
        if (op == 0) continue;
        if (op == 30) continue;   // label
        if (op == 28) {   // ret
            return true;
        }
        if (op == 42) { [x->body appendString:@"  } else {\n"]; continue; }
        if (op == 43 || op == 39) { [x->body appendString:@"  }\n"]; continue; }
        if (op == 29) { [x->body appendString:@"  }}\n"]; continue; }
        if (op == 44) { [x->body appendString:@"  break;\n"]; continue; }
        if (op == 40) { [x->body appendFormat:@"  if (%@) {\n", source(x, a[0], 0)]; continue; }
        if (op == 41 || op == 45) {
            NSString *one = source(x, a[0], 0), *two = source(x, a[1], 0);
            [x->body appendFormat:op == 41 ? @"  if (float4(%@).x %s float4(%@).x) {\n" : @"  if (float4(%@).x %s float4(%@).x) break;\n",
                one, comparisons[controls & 7], two];
            continue;
        }
        if (op == 38) {
            int k = x->loops++;
            [x->body appendFormat:@"  for (int i%d = 0; i%d < int4(%@).x; i%d++) {\n", k, k, source(x, a[0], 0), k];
            continue;
        }
        if (op == 27) {   // loop aL, i#
            int k = x->loops++;
            NSString *count = source(x, a[1], 0);
            [x->body appendFormat:@"  { int aL = int4(%@).y; for (int i%d = 0; i%d < int4(%@).x; i%d++, aL += int4(%@).z) {\n", count, k, k, count, k, count];
            continue;
        }
        if (op == 25 || op == 26) {   // call, callnz
            const uint32_t *to = x->labels[a[0] & 15];
            if (!to || x->calls > 4) return false;
            if (op == 26) [x->body appendFormat:@"  if (%@) {\n", source(x, a[1], 0)];
            x->calls++;
            if (!translate_from(x, to)) return false;
            x->calls--;
            if (op == 26) [x->body appendString:@"  }\n"];
            continue;
        }
        if (op == 65) {   // texkill
            int n = a[0] & 7;
            if (x->pixel && x->major < 2 && x->minor < 4) [x->body appendFormat:@"  if (any(in.t%d.xyz < 0)) discard_fragment();\n", n];
            else [x->body appendFormat:@"  if (any(%@.xyz < 0)) discard_fragment();\n",
                     register_type(a[0]) == 3 && x->major >= 2 ? [NSString stringWithFormat:@"in.t%d", n] : destination(x, a[0])];
            continue;
        }

        // What reads and writes the textures of models before 2.
        bool old_texture = x->pixel && x->major < 2 && ((op >= 64 && op <= 77) || (op >= 82 && op <= 86));
        // An indexed destination has a token of its own, before the sources.
        if (x->major >= 3 && length && a[0] & 0x2000) {
            ONCE("a shader indexes the register it writes\n");
            return false;
        }
        NSString *src[3] = {@"", @"", @""};
        const uint32_t *q = a + 1;
        uint32_t raw[3] = {0};
        int sources = 0;
        while (q < p && sources < 3) {
            uint32_t t = *q++, relative = 0;
            if (t & 0x2000 && x->major >= 2) relative = *q++;
            raw[sources] = t;
            src[sources++] = register_type(t) == 10 ? @"" : source(x, t, relative);
        }
        NSString *s1 = src[0], *s2 = src[1], *s3 = src[2];
        NSString *v = nil;
        int n = a[0] & 0x7ff;
        x->held = nil;
        // An instruction paired with the one before runs beside it.
        if (x->major < 2 && p < end && *p & 0x40000000 && !old_texture) {
            NSString *d = destination(x, a[0]);
            int k = x->held_count++;
            [x->body appendFormat:@"  float4 co%d = %@;\n", k, d];
            x->held = d, x->held_as = [NSString stringWithFormat:@"co%d", k];
        }
        NSString *kept = x->held, *kept_as = x->held_as;
        if (x->held) x->held = nil;
        if (old_texture) {
            NSString *coordinates = [NSString stringWithFormat:@"in.t%d", n & 7];
            switch (op) {
            case 64:   // texcoord, texcrd
                v = sources ? s1 : [NSString stringWithFormat:@"saturate(float4(%@.xyz, 1))", coordinates];
                break;
            case 66:   // tex, texld
                v = sampled(x, n & 15, sources ? s1 : coordinates, @"");
                break;
            case 67: case 68: {
                NSString *at = [NSString stringWithFormat:@"(%@.xy + float2(dot(bump[%d].xz, %@.xy), dot(bump[%d].yw, %@.xy)))",
                                coordinates, 2 * n, s1, 2 * n, s1];
                v = sampled(x, n, [NSString stringWithFormat:@"float4(%@, 0, 0)", at], @"");
                if (op == 68) v = [NSString stringWithFormat:@"%@ * saturate(%@.z * bump[%d].x + bump[%d].y)", v, s1, 2 * n + 1, 2 * n + 1];
                break;
            }
            case 69: v = sampled(x, n, [NSString stringWithFormat:@"float4(%@.wx, 0, 0)", s1], @""); break;
            case 70: v = sampled(x, n, [NSString stringWithFormat:@"float4(%@.yz, 0, 0)", s1], @""); break;
            case 82: v = sampled(x, n, s1, @""); break;
            case 71: case 73:   // a row of a matrix
                [x->body appendFormat:@"  float m%d = dot(%@.xyz, float4(%@).xyz);\n", n, coordinates, s1];
                continue;
            case 72: v = sampled(x, n, [NSString stringWithFormat:@"float4(m%d, dot(%@.xyz, float4(%@).xyz), 0, 0)", n - 1, coordinates, s1], @""); break;
            case 74: case 76: case 77: case 86: {
                NSString *u = [NSString stringWithFormat:@"float3(m%d, m%d, dot(%@.xyz, float4(%@).xyz))", n - 2, n - 1, coordinates, s1];
                if (op == 86) v = [NSString stringWithFormat:@"float4(%@, 1)", u];
                else if (op == 74) v = sampled(x, n, [NSString stringWithFormat:@"float4(%@, 0)", u], @"");
                else {
                    NSString *eye = op == 76 ? [NSString stringWithFormat:@"float4(%@).xyz", s2]
                        : [NSString stringWithFormat:@"float3(in.t%d.w, in.t%d.w, in.t%d.w)", n - 2, n - 1, n];
                    [x->body appendFormat:@"  float3 n%d = %@, e%d = %@;\n", n, u, n, eye];
                    v = sampled(x, n, [NSString stringWithFormat:@"float4(2 * dot(n%d, e%d) / max(dot(n%d, n%d), 1e-8) * n%d - e%d, 0)",
                                       n, n, n, n, n, n], @"");
                }
                break;
            }
            case 83: v = sampled(x, n, [NSString stringWithFormat:@"float4(dot(%@.xyz, float4(%@).xyz), 0, 0, 0)", coordinates, s1], @""); break;
            case 85: v = [NSString stringWithFormat:@"float4(dot(%@.xyz, float4(%@).xyz))", coordinates, s1]; break;
            default:
                ONCE("a shader uses instruction %u\n", op);
                return false;
            }
        } else {
            switch (op) {
            case 1: case 46: v = s1; break;
            case 2: v = [NSString stringWithFormat:@"%@ + %@", s1, s2]; break;
            case 3: v = [NSString stringWithFormat:@"%@ - %@", s1, s2]; break;
            case 4: v = [NSString stringWithFormat:@"%@ * %@ + %@", s1, s2, s3]; break;
            case 5: v = [NSString stringWithFormat:@"%@ * %@", s1, s2]; break;
            case 6: v = [NSString stringWithFormat:@"(float4(%@).x == 0.0 ? 3.4e38 : 1.0 / float4(%@).x)", s1, s1]; break;
            case 7: v = [NSString stringWithFormat:@"rsqrt(abs(float4(%@).x))", s1]; break;
            case 8: v = [NSString stringWithFormat:@"dot(float4(%@).xyz, float4(%@).xyz)", s1, s2]; break;
            case 9: v = [NSString stringWithFormat:@"dot(float4(%@), float4(%@))", s1, s2]; break;
            case 10: v = [NSString stringWithFormat:@"min(%@, %@)", s1, s2]; break;
            case 11: v = [NSString stringWithFormat:@"max(%@, %@)", s1, s2]; break;
            case 12: v = [NSString stringWithFormat:@"float4(%@ < %@)", s1, s2]; break;
            case 13: v = [NSString stringWithFormat:@"float4(%@ >= %@)", s1, s2]; break;
            case 14: case 78 + 1000: v = [NSString stringWithFormat:@"exp2(float4(%@).x)", s1]; break;
            case 15: v = [NSString stringWithFormat:@"log2(abs(float4(%@).x))", s1]; break;
            case 16:   // lit
                v = [NSString stringWithFormat:@"float4(1, max(%@.x, 0.0), %@.x > 0 ? pow(max(%@.y, 0.0), clamp(%@.w, -128.0, 128.0)) : 0.0, 1)", s1, s1, s1, s1];
                break;
            case 17: v = [NSString stringWithFormat:@"float4(1, %@.y * %@.y, %@.z, %@.w)", s1, s2, s1, s2]; break;
            case 18: v = [NSString stringWithFormat:@"mix(float4(%@), float4(%@), float4(%@))", s3, s2, s1]; break;
            case 19: v = [NSString stringWithFormat:@"fract(%@)", s1]; break;
            case 32: v = [NSString stringWithFormat:@"pow(abs(float4(%@).x), float4(%@).x)", s1, s2]; break;
            case 33: v = [NSString stringWithFormat:@"float4(cross(float4(%@).xyz, float4(%@).xyz), 1)", s1, s2]; break;
            case 34: v = [NSString stringWithFormat:@"sign(%@)", s1]; break;
            case 35: v = [NSString stringWithFormat:@"abs(%@)", s1]; break;
            case 36: v = [NSString stringWithFormat:@"float4(%@) * rsqrt(dot(float4(%@).xyz, float4(%@).xyz))", s1, s1, s1]; break;
            case 37: v = [NSString stringWithFormat:@"float4(cos(float4(%@).x), sin(float4(%@).x), 0, 0)", s1, s1]; break;
            case 78: v = [NSString stringWithFormat:@"float4(exp2(floor(float4(%@).w)), fract(float4(%@).w), exp2(float4(%@).w), 1)", s1, s1, s1]; break;
            case 79: v = [NSString stringWithFormat:@"log2(abs(float4(%@).w))", s1]; break;
            case 80: v = [NSString stringWithFormat:@"select(float4(%@), float4(%@), float4(%@) > 0.5)", s3, s2, s1]; break;
            case 88: v = [NSString stringWithFormat:@"select(float4(%@), float4(%@), float4(%@) >= 0)", s3, s2, s1]; break;
            case 89:   // bem
                v = [NSString stringWithFormat:@"float4(float4(%@).xy + float2(dot(bump[%d].xz, float4(%@).xy), dot(bump[%d].yw, float4(%@).xy)), 0, 0)",
                     s1, 2 * n, s2, 2 * n, s2];
                break;
            case 90: v = [NSString stringWithFormat:@"dot(float4(%@).xy, float4(%@).xy) + float4(%@).x", s1, s2, s3]; break;
            case 91: v = [NSString stringWithFormat:@"dfdx(float4(%@))", s1]; break;
            case 92: v = [NSString stringWithFormat:@"dfdy(float4(%@))", s1]; break;
            case 66: {   // texld, and its projected and biased forms
                int sampler = raw[1] & 15, shape = x->shapes >> 2 * sampler & 3;
                NSString *at = s1, *extra = @"";
                if (controls == 1) at = [NSString stringWithFormat:@"(float4(%@) / float4(%@).w)", s1, s1];
                if (controls == 2 && x->pixel) extra = [NSString stringWithFormat:@", bias(float4(%@).w)", s1];
                (void)shape;
                v = sampled(x, sampler, at, extra);
                break;
            }
            case 93: {   // texldd
                int sampler = raw[1] & 15, shape = x->shapes >> 2 * sampler & 3;
                NSString *from = [NSString stringWithFormat:@"float4(%@)", s3];
                v = [NSString stringWithFormat:@"float4(%@)", s1];
                uint32_t t = *q;
                NSString *down = source(x, t, 0);
                v = sampled(x, sampler, s1, [NSString stringWithFormat:@", gradient%s(%@.%s, float4(%@).%s)",
                    shape == CUBE ? "cube" : shape == VOLUME ? "3d" : "2d", from, shape ? "xyz" : "xy", down, shape ? "xyz" : "xy"]);
                break;
            }
            case 95: v = sampled(x, raw[1] & 15, s1, [NSString stringWithFormat:@", level(float4(%@).w)", s1]); break;
            case 20: case 21: case 22: case 23: case 24: {
                // Rows of a matrix in consecutive registers: constants, mostly, but
                // skinning shaders blend theirs into temporary ones.
                int rows = op == 20 || op == 22 ? 4 : op == 24 ? 2 : 3, wide = op == 20 || op == 21;
                int base = a[2] & 0x7ff;
                NSMutableArray *parts = [NSMutableArray array];
                for (int i = 0; i < 4; i++) {
                    uint32_t next = (a[2] & ~0x7ffu) | ((base + i) & 0x7ff);
                    NSString *row = i < rows ? source(x, next, x->major >= 2 && next & 0x2000 ? a[3] : 0) : nil;
                    [parts addObject:i < rows ? [NSString stringWithFormat:wide ? @"dot(float4(%@), %@)" : @"dot(float4(%@).xyz, %@.xyz)", s1, row] : @"0"];
                }
                v = [NSString stringWithFormat:@"float4(%@)", [parts componentsJoinedByString:@", "]];
                break;
            }
            default:
                ONCE("a shader uses instruction %u\n", op);
                return false;
            }
        }
        x->held = nil;
        if (op == 46 && register_type(a[0]) == 3) {
            [x->body appendFormat:@"  a0 = int4(rint(float4(%@)));\n", v];
        } else {
            assign(x, a[0], v);
            if (!x->pixel && register_type(a[0]) == 3) [x->body appendString:@"  a0 = int4(floor(a0f));\n"];
        }
        x->held = kept, x->held_as = kept_as;
    }
    return true;
}

// The source of a function for this code, or nil for what cannot be translated.
static NSString *translate(struct shader *s, bool pixel, uint32_t shapes) {
    const uint32_t *p = s->code, *end = s->code + s->words;
    struct translation x = {.pixel = pixel, .major = p[0] >> 8 & 0xff, .minor = p[0] & 0xff, .shapes = shapes, .end = end};
    x.body = [NSMutableString string], x.locals = [NSMutableString string];
    for (int i = 0; i < 17; i++)
        if (s->declared[i]) {
            x.inputs[i] = [NSString stringWithFormat:@"vin.a%d_", s->declared[i] - 1];
            x.used_inputs |= 1u << (s->declared[i] - 1);
        }
    // Where the subroutines are: a label follows the return of what is before.
    for (const uint32_t *q = p + 1; q < end && *q != 0xffff;) {
        uint32_t head = *q++, op = head & 0xffff;
        if (op == 0xfffe) q += head >> 16 & 0x7fff;
        else if (x.major >= 2) {
            if (op == 30) x.labels[q[0] & 15] = q + (head >> 24 & 15);
            q += head >> 24 & 15;
        }
    }
    if (!translate_from(&x, p + 1) || x.failed) return nil;
    s->inputs = x.used_inputs, s->samplers = x.samplers;
    s->untyped = pixel && x.major < 2;

    NSMutableString *out = [NSMutableString stringWithString:@"#include <metal_stdlib>\nusing namespace metal;\n" VARYINGS];
    if (!pixel) {
        [out appendString:@"struct In {\n"];
        for (int i = 0; i <= 16; i++)
            if (x.used_inputs >> i & 1) [out appendFormat:@"  float4 a%d [[attribute(%d)]];\n", i, i];
        [out appendString:@"};\nstruct Vin {\n"];
        for (int i = 0; i <= 16; i++)
            if (x.used_inputs >> i & 1) [out appendFormat:@"  float4 a%d_;\n", i];
        [out appendString:@"  float unused; };\nvertex V shade(In given [[stage_in]], constant float4 *c [[buffer(17)]], constant float2 &half_pixel [[buffer(18)]],\n"
                           "               constant float *scale [[buffer(21)]], constant int4 *ci [[buffer(22)]], constant int *cb [[buffer(23)]]) {\n"
                           "  Vin vin = {};\n"];
        for (int i = 0; i <= 16; i++)
            if (x.used_inputs >> i & 1) [out appendFormat:@"  vin.a%d_ = given.a%d * scale[%d];\n", i, i, i];
        [out appendString:@"  V out = {}; out.color0 = float4(1); out.size = 1; out.fog = 1; float4 trash = 0; float4 a0f = 0; int4 a0 = 0; int aL = 0;\n"];
    } else {
        [out appendString:@FINISH "struct O {\n  float4 c0 [[color(0)]];\n"];
        for (int i = 1; i < 4; i++)
            if (x.outputs_color >> i & 1) [out appendFormat:@"  float4 c%d [[color(%d)]];\n", i, i];
        if (x.depth_out) [out appendString:@"  float depth [[depth(any)]];\n"];
        [out appendString:@"};\nfragment O shade(F in [[stage_in]], bool front [[front_facing]], constant float4 *c [[buffer(10)]], constant float4 *after [[buffer(11)]],\n"
                           "               constant int4 *ci [[buffer(13)]], constant int *cb [[buffer(14)]], constant float4 *bump [[buffer(15)]]"];
        for (int i = 0; i < 16; i++)
            if (x.samplers >> i & 1) {
                int shape = x.shapes >> 2 * i & 3;
                [out appendFormat:@", %s<float> tex%d [[texture(%d)]], sampler smp%d [[sampler(%d)]]",
                    shape == CUBE ? "texturecube" : shape == VOLUME ? "texture3d" : "texture2d", i, i, i, i];
            }
        [out appendString:@") {\n  O o = {}; float4 trash = 0; int4 a0 = 0; int aL = 0;\n"];
        if (x.major < 2)
            for (int i = 0; i < 8; i++) [out appendFormat:@"  float4 t%d = in.t%d;\n", i, i];
    }
    for (int i = 0; i < 32; i++) [out appendFormat:@"  float4 r%d = 0;\n", i];
    [out appendString:x.locals];
    [out appendString:x.body];
    if (pixel) {
        if (x.major < 2) [out appendString:@"  o.c0 = saturate(r0);\n"];
        [out appendString:@"  o.c0 = finish(o.c0, in, after);\n  return o;\n}\n"];
    } else {
        [out appendString:@"  out.position.x -= half_pixel.x * out.position.w;\n  out.position.y += half_pixel.y * out.position.w;\n  return out;\n}\n"];
    }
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

// The function of a shader for textures of these shapes.
static id<MTLFunction> function_of(struct device *d, struct shader *s, uint32_t shapes) {
    if (!s->untyped || !shapes) return s->function;
    id<MTLFunction> f = s->variants[@(shapes)];
    if (f) return f;
    struct shader made = {.code = s->code, .words = s->words};
    NSString *text = translate(&made, true, shapes);
    if (!text || !compile(d->gpu, &made, text)) return nil;
    if (!s->variants) s->variants = [NSMutableDictionary new];
    s->variants[@(shapes)] = made.function;
    [made.function release];
    [made.library release];
    return s->variants[@(shapes)];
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
        NSString *text = translate(s, pixel, 0);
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
// Private data, by object and identifier.
static NSMutableDictionary *private_data;
static NSString *key_of(struct object *o, const uint32_t *id) {
    return [NSString stringWithFormat:@"%p %08x%08x%08x%08x", o, id[0], id[1], id[2], id[3]];
}

// What a device holds stays while it is set.
static void hold(struct object **slot, struct object *o) {
    if (o) o->refs++;
    if (*slot) w_d3d9_Release(*slot);
    *slot = o;
}
#define HOLD(slot, o) hold((struct object **)&(slot), (struct object *)(o))
static struct object **objects_of(struct state *s) { return (struct object **)((uint8_t *)s + OBJECTS_AT); }

struct volume { struct object o; struct texture *texture; uint32_t level; };
static void release_texture_of(struct object *o);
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
        [t->sampled release];
        [t->gpu release];
        for (int l = 0; l < 6 * 16; l++) free(t->bytes[l]);
        break;
    }
    case SURFACE: {
        struct surface *s = (struct surface *)o;
        [s->target release];
        free(s->bytes);
        if (s->texture) {
            s->texture->level[slot_of(s->face, s->level)] = NULL;
            w_d3d9_Release(&s->texture->o);
        }
        break;
    }
    case VSHADER: case PSHADER: {
        // Pipelines made from it stay; it is only its code that goes.
        struct shader *s = (struct shader *)o;
        [s->variants release];
        [s->function release];
        [s->library release];
        free(s->code);
        break;
    }
    case SWAPCHAIN: {
        struct swapchain *c = (struct swapchain *)o;
        if (c->back) w_d3d9_Release(&c->back->o);
        break;
    }
    case VOLUME_LEVEL:
        // The texture was kept for as long as its level was.
        release_texture_of(o);
        break;
    case STATEBLOCK: {
        struct stateblock *b = (struct stateblock *)o;
        for (size_t i = 0; i < OBJECTS; i++) w_d3d9_Release(objects_of(&b->values)[i]);
        break;
    }
    case DEVICE: {
        struct device *d = (struct device *)o;
        end_pass(d);
        [d->commands release];
        [d->pipelines release];
        [d->depths release];
        [d->samplers release];
        [d->fixed release];
        [d->palettes release];
        [d->queue release];
        [d->gpu release];
        if (current_device == d) current_device = NULL;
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
// The sizes that programs look for, and then the screen's own.
static const uint32_t mode_sizes[][2] = {{640, 480}, {800, 600}, {1024, 768}, {1280, 720}, {1280, 1024}, {1600, 900}, {1920, 1080}};
#define MODE_SIZES (sizeof mode_sizes / sizeof *mode_sizes)
int w_IDirect3D9_GetAdapterModeCount(struct object *f, uint32_t adapter, uint32_t format) {
    return format == X8R8G8B8 || format == R5G6B5 ? MODE_SIZES + 1 : 0;
}
int w_IDirect3D9_EnumAdapterModes(struct object *f, uint32_t adapter, uint32_t format, uint32_t n, uint32_t *to) {
    if ((format != X8R8G8B8 && format != R5G6B5) || n > MODE_SIZES) return INVALIDCALL;
    mode(to);
    if (n < MODE_SIZES) to[0] = mode_sizes[n][0], to[1] = mode_sizes[n][1];
    to[3] = format;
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
    bool depth = is_depth(format);
    // Depth can be drawn to but not read back as a texture.
    if (usage & 2) return depth && resource == 1 ? 0 : NOTAVAILABLE;
    if (resource == 4 && (usage & 1 || blocks(format))) return NOTAVAILABLE;
    if (usage & 1) return known_format(format) && !blocks(format) && format != L8 && format != A8 && format != A8L8 ? 0 : NOTAVAILABLE;
    return known_format(format) && !is_depth(format) ? 0 : NOTAVAILABLE;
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
    c[14] = 0x00084208;            // shading: Gouraud color, specular, alpha and fog
    c[15] = 0x0001e85f;            // textures
    c[16] = 0x03030700;            // filters
    c[19] = 0x3f;                  // addressing
    c[22] = c[23] = 16384;         // texture size
    c[25] = 8192, c[26] = 8192, c[27] = 16;
    c[35] = 0x001fffff;            // vertex formats
    c[36] = 0x03ffffff;            // texture operations
    c[37] = 8, c[38] = 8;
    c[40] = 8, c[41] = 6;
    c[42] = 4, c[43] = 255;        // matrices blended into one vertex, and to choose among
    ((float *)c)[44] = 64;         // point size
    c[45] = 0x555555, c[46] = 0xffffff, c[47] = 4, c[48] = 508;
    c[49] = 0xfffe0300, c[50] = 256, c[51] = 0xffff0300;
    c[59] = 4;                     // simultaneous render targets
    c[60] = 0x03000300;            // StretchRect filters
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
    end_pass(d);
    for (int i = 0; i < 4; i++) HOLD(d->color[i], NULL);
    HOLD(d->depth, NULL);
    if (d->back) w_d3d9_Release(&d->back->o);
    if (d->depth_surface) w_d3d9_Release(&d->depth_surface->o);
    d->back = surface_new(p->width, p->height, p->format);
    d->back->usage = 1;
    target_of(d, d->back);
    d->depth_surface = surface_new(p->width, p->height, p->depth_format ?: D24S8);
    d->depth_surface->usage = 2;
    HOLD(d->color[0], d->back);
    HOLD(d->depth, d->depth_surface);
    d->clear_color = d->clear_depth = d->clear_stencil = true;
    d->cleared = MTLClearColorMake(0, 0, 0, 1), d->z = 1;
    d->s.viewport = (typeof(d->s.viewport)){0, 0, p->width, p->height, 0, 1};
    d->s.scissor = (rect){0, 0, p->width, p->height};
    return 0;
}

static void identity(matrix *m) {
    *m = (matrix){{1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1}};
}
static void defaults(struct device *d) {
    struct state *s = &d->s;
    memset(s->states, 0, sizeof s->states);
    memset(s->stage, 0, sizeof s->stage);
    memset(s->sampler, 0, sizeof s->sampler);
    memset(s->lit, 0, sizeof s->lit);
    for (int i = 0; i < 16; i++) d->streams[i].frequency = 1;
    for (int i = 0; i < 17; i++) d->scale[i] = 1;
    // Stencil: keep, compare always, all bits. Colour: all channels.
    s->states[53] = s->states[54] = s->states[55] = s->states[186] = s->states[187] = s->states[188] = 1;
    s->states[56] = s->states[189] = 8, s->states[58] = s->states[59] = 0xffffffff;
    s->states[190] = s->states[191] = s->states[192] = 15;
    s->states[193] = 0xffffffff, s->states[207] = 2, s->states[208] = 1, s->states[209] = 1;
    d->s.states[7] = d->present.depth_stencil != 0;
    s->states[8] = 3, s->states[14] = 1, s->states[19] = 2, s->states[20] = 1, s->states[22] = 3, s->states[23] = 4;
    s->states[25] = 8, s->states[60] = 0xffffffff, s->states[137] = 1, s->states[141] = 1, s->states[145] = 1, s->states[146] = 2, s->states[168] = 15, s->states[171] = 1;
    for (int i = 0; i < 8; i++) {
        uint32_t *t = s->stage[i];
        t[1] = i ? 1 : 4, t[2] = 2, t[3] = 1, t[4] = i ? 1 : 2, t[5] = 2, t[6] = 1, t[11] = i, t[26] = t[27] = t[28] = 1;
        identity(&s->texture_matrix[i]);
    }
    for (int i = 0; i < 16; i++) s->sampler[i][1] = s->sampler[i][2] = s->sampler[i][3] = 1, s->sampler[i][5] = s->sampler[i][6] = 1, s->sampler[i][10] = 1;
    identity(&s->world), identity(&s->view), identity(&s->projection);
    for (int i = 0; i < 255; i++) identity(&s->blended[i]);
}

// There is no changing the screen's mode: a program that asks for the whole
// screen gets a window of the size that it asked for.
static void fit(const struct device *d, const struct present *p) {
    extern void w_fill_screen(uint64_t, int, int);
    if (!p->windowed && d->window && p->width && p->height) w_fill_screen(d->window, p->width, p->height);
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
        current_device = d;
        fit(d, p);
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
static int slice_of(const struct surface *s) { return s->texture ? s->face : 0; }
static int mip_of(const struct surface *s) { return s->texture ? s->level : 0; }
// The size of what is drawn to.
static rect area_of(struct device *d) {
    struct surface *s = d->color[0] ?: d->depth;
    return (rect){0, 0, s ? s->width : 1, s ? s->height : 1};
}
// A depth buffer smaller than the target is left out.
static struct surface *depth_of(struct device *d) {
    rect a = area_of(d);
    return d->depth && d->depth->width >= a.right && d->depth->height >= a.bottom ? d->depth : NULL;
}
static id<MTLRenderCommandEncoder> pass(struct device *d) {
    if (d->pass) return d->pass;
    if (!d->commands) d->commands = [[d->queue commandBuffer] retain];
    MTLRenderPassDescriptor *r = [MTLRenderPassDescriptor renderPassDescriptor];
    for (int i = 0; i < 4; i++) {
        struct surface *s = d->color[i];
        if (!s) continue;
        r.colorAttachments[i].texture = target_of(d, s);
        r.colorAttachments[i].slice = slice_of(s), r.colorAttachments[i].level = mip_of(s);
        r.colorAttachments[i].loadAction = d->clear_color ? MTLLoadActionClear : MTLLoadActionLoad;
        r.colorAttachments[i].clearColor = d->cleared;
        r.colorAttachments[i].storeAction = MTLStoreActionStore;
    }
    struct surface *z = depth_of(d);
    if (z) {
        id<MTLTexture> t = target_of(d, z);
        r.depthAttachment.texture = t, r.depthAttachment.level = mip_of(z);
        r.depthAttachment.loadAction = d->clear_depth ? MTLLoadActionClear : MTLLoadActionLoad;
        r.depthAttachment.clearDepth = d->z;
        r.depthAttachment.storeAction = MTLStoreActionStore;
        r.stencilAttachment.texture = t, r.stencilAttachment.level = mip_of(z);
        r.stencilAttachment.loadAction = d->clear_stencil ? MTLLoadActionClear : MTLLoadActionLoad;
        r.stencilAttachment.clearStencil = d->stencil;
        r.stencilAttachment.storeAction = MTLStoreActionStore;
    }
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

// Fills and copies are drawn as one triangle over the viewport.
static NSString *const helpers = @"#include <metal_stdlib>\nusing namespace metal;\n"
    "struct V { float4 position [[position]]; float2 at; };\n"
    "vertex V corner(uint i [[vertex_id]], constant float &z [[buffer(0)]]) {\n"
    "  V out; float2 p = float2((i << 1) & 2, i & 2); out.at = p; out.position = float4(p.x * 2 - 1, 1 - p.y * 2, z, 1); return out;\n}\n"
    "struct O { float4 c0 [[color(0)]]; float4 c1 [[color(1)]]; float4 c2 [[color(2)]]; float4 c3 [[color(3)]]; };\n"
    "fragment O fill(constant float4 &c [[buffer(0)]]) { return {c, c, c, c}; }\n"
    "fragment float4 stretch(V in [[stage_in]], constant float4 &part [[buffer(0)]], texture2d<float> t [[texture(0)]], sampler s [[sampler(0)]]) {\n"
    "  return t.sample(s, part.xy + in.at * part.zw);\n}\n";
static id<MTLFunction> helper(struct device *d, NSString *name) {
    id<MTLFunction> f = d->fixed[name];
    if (f) return f;
    NSError *error = nil;
    id<MTLLibrary> library = [[d->gpu newLibraryWithSource:helpers options:nil error:&error] autorelease];
    f = [[library newFunctionWithName:name] autorelease];
    if (f) d->fixed[name] = f;
    return f;
}

// Clear part of the targets, as the flags of Clear say.
static void clear_part(struct device *d, rect part, uint32_t flags, const float *color, float z, uint32_t stencil) {
    rect a = area_of(d);
    if (part.left < a.left) part.left = a.left;
    if (part.top < a.top) part.top = a.top;
    if (part.right > a.right) part.right = a.right;
    if (part.bottom > a.bottom) part.bottom = a.bottom;
    if (part.right <= part.left || part.bottom <= part.top) return;
    MTLRenderPipelineDescriptor *p = [[MTLRenderPipelineDescriptor new] autorelease];
    p.vertexFunction = helper(d, @"corner"), p.fragmentFunction = helper(d, @"fill");
    NSMutableString *key = [NSMutableString stringWithFormat:@"clear %u", flags & 1];
    for (int i = 0; i < 4; i++) {
        if (!d->color[i]) continue;
        p.colorAttachments[i].pixelFormat = target_of(d, d->color[i]).pixelFormat;
        p.colorAttachments[i].writeMask = flags & 1 ? MTLColorWriteMaskAll : MTLColorWriteMaskNone;
        [key appendFormat:@" %d:%lu", i, (unsigned long)p.colorAttachments[i].pixelFormat];
    }
    struct surface *depth = depth_of(d);
    if (depth) p.depthAttachmentPixelFormat = p.stencilAttachmentPixelFormat = MTLPixelFormatDepth32Float_Stencil8, [key appendString:@" z"];
    id<MTLRenderPipelineState> pipeline = d->pipelines[key];
    if (!pipeline) {
        NSError *error = nil;
        pipeline = [[d->gpu newRenderPipelineStateWithDescriptor:p error:&error] autorelease];
        if (!pipeline) {
            ONCE("Metal does not accept a pipeline: %s\n", error.localizedDescription.UTF8String);
            return;
        }
        d->pipelines[key] = pipeline;
    }
    NSString *dk = [NSString stringWithFormat:@"clear %u", flags & 6];
    id<MTLDepthStencilState> ds = d->depths[dk];
    if (!ds) {
        MTLDepthStencilDescriptor *desc = [[MTLDepthStencilDescriptor new] autorelease];
        desc.depthCompareFunction = MTLCompareFunctionAlways;
        desc.depthWriteEnabled = (flags & 2) != 0;
        if (flags & 4) {
            MTLStencilDescriptor *st = [[MTLStencilDescriptor new] autorelease];
            st.depthStencilPassOperation = MTLStencilOperationReplace;
            desc.frontFaceStencil = st, desc.backFaceStencil = st;
        }
        d->depths[dk] = ds = [[d->gpu newDepthStencilStateWithDescriptor:desc] autorelease];
    }
    id<MTLRenderCommandEncoder> e = pass(d);
    [e setRenderPipelineState:pipeline];
    if (depth) [e setDepthStencilState:ds], [e setStencilReferenceValue:stencil];
    [e setCullMode:MTLCullModeNone];
    [e setTriangleFillMode:MTLTriangleFillModeFill];
    [e setDepthBias:0 slopeScale:0 clamp:0];
    [e setViewport:(MTLViewport){0, 0, a.right, a.bottom, 0, 1}];
    [e setScissorRect:(MTLScissorRect){part.left, part.top, part.right - part.left, part.bottom - part.top}];
    [e setVertexBytes:&z length:sizeof z atIndex:0];
    [e setFragmentBytes:color length:16 atIndex:0];
    [e drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:3];
}

static void argb(uint32_t c, float *to) {
    to[0] = (c >> 16 & 255) / 255.f, to[1] = (c >> 8 & 255) / 255.f, to[2] = (c & 255) / 255.f, to[3] = (c >> 24) / 255.f;
}
int w_IDirect3DDevice9_Clear(struct device *d, uint32_t count, const rect *rects, uint32_t flags, uint32_t color, float z, uint32_t stencil) {
    float c[4];
    argb(color, c);
    rect a = area_of(d), v = {d->s.viewport.x, d->s.viewport.y, d->s.viewport.x + d->s.viewport.width, d->s.viewport.y + d->s.viewport.height};
    if (d->s.states[174]) {
        if (d->s.scissor.left > v.left) v.left = d->s.scissor.left;
        if (d->s.scissor.top > v.top) v.top = d->s.scissor.top;
        if (d->s.scissor.right < v.right) v.right = d->s.scissor.right;
        if (d->s.scissor.bottom < v.bottom) v.bottom = d->s.scissor.bottom;
    }
    @autoreleasepool {
        if (!(count && rects) && v.left <= 0 && v.top <= 0 && v.right >= a.right && v.bottom >= a.bottom) {
            // All of the targets: the next pass starts so.
            end_pass(d);
            if (flags & 1) d->clear_color = true, d->cleared = MTLClearColorMake(c[0], c[1], c[2], c[3]);
            if (flags & 2) d->clear_depth = true, d->z = z;
            if (flags & 4) d->clear_stencil = true, d->stencil = stencil;
            pass(d);
        } else if (!(count && rects)) {
            clear_part(d, v, flags, c, z, stencil);
        } else {
            for (uint32_t i = 0; i < count; i++) {
                rect r = rects[i];
                if (r.left < v.left) r.left = v.left;
                if (r.top < v.top) r.top = v.top;
                if (r.right > v.right) r.right = v.right;
                if (r.bottom > v.bottom) r.bottom = v.bottom;
                clear_part(d, r, flags, c, z, stencil);
            }
        }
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
    [blit copyFromTexture:target_of(d, d->back) sourceSlice:0 sourceLevel:0 sourceOrigin:MTLOriginMake(0, 0, 0)
               sourceSize:MTLSizeMake(width, height, 1) toBuffer:pixels destinationOffset:0
   destinationBytesPerRow:width * 4 destinationBytesPerImage:(NSUInteger)width * height * 4];
    [blit endEncoding];
    [c commit];
    [c waitUntilCompleted];
    CGColorSpaceRef colors = CGColorSpaceCreateDeviceRGB();
    CGContextRef cg = CGBitmapContextCreate(pixels.contents, width, height, 8, width * 4, colors,
                                            kCGBitmapByteOrder32Little | (CGBitmapInfo)kCGImageAlphaNoneSkipFirst);
    CGImageRef image = CGBitmapContextCreateImage(cg);
    NSBitmapImageRep *rep = [[[NSBitmapImageRep alloc] initWithCGImage:image] autorelease];
    [[rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:@(file) atomically:YES];
    CGImageRelease(image), CGContextRelease(cg), CGColorSpaceRelease(colors);
    [pixels release];
}

extern void w_pump_events(void);
int w_IDirect3DDevice9_Present(struct device *d, const rect *from, const rect *to, handle window, const void *dirty) {
    w_pump_events();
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
                [blit copyFromTexture:target_of(d, d->back) sourceSlice:0 sourceLevel:0 sourceOrigin:MTLOriginMake(0, 0, 0)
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
        fit(d, p);
        make_buffers(d, p);
        defaults(d);
    }
    return 0;
}

int w_IDirect3DDevice9_GetBackBuffer(struct device *d, uint32_t chain, uint32_t n, uint32_t type, struct surface **to) {
    give(to, d->back);
    return 0;
}

// ---- What is drawn to --------------------------------------------------------

#define NOTFOUND 0x88760866
int w_IDirect3DDevice9_GetRenderTarget(struct device *d, uint32_t n, struct surface **to) {
    struct surface *s = n < 4 ? d->color[n] : NULL;
    give(to, s);
    return s ? 0 : NOTFOUND;
}
int w_IDirect3DDevice9_SetRenderTarget(struct device *d, uint32_t n, struct surface *s) {
    if (n >= 4 || (!n && !s) || (s && !(s->usage & 1))) return INVALIDCALL;
    if (d->color[n] != s) {
        @autoreleasepool {
            if (d->clear_color || d->clear_depth) pass(d);
            end_pass(d);
        }
        HOLD(d->color[n], s);
    }
    if (!n) {
        d->s.viewport = (typeof(d->s.viewport)){0, 0, s->width, s->height, 0, 1};
        d->s.scissor = (rect){0, 0, s->width, s->height};
    }
    return 0;
}
int w_IDirect3DDevice9_GetDepthStencilSurface(struct device *d, struct surface **to) {
    give(to, d->depth);
    return d->depth ? 0 : NOTFOUND;
}
int w_IDirect3DDevice9_SetDepthStencilSurface(struct device *d, struct surface *s) {
    if (s && !(s->usage & 2)) return INVALIDCALL;
    if (d->depth != s) {
        @autoreleasepool {
            if (d->clear_color || d->clear_depth) pass(d);
            end_pass(d);
        }
        HOLD(d->depth, s);
    }
    return 0;
}
int w_IDirect3DDevice9_CreateRenderTarget(struct device *d, uint32_t width, uint32_t height, uint32_t format, uint32_t samples,
                                         uint32_t quality, int lockable, struct surface **to, void *share) {
    if (!known_format(format) || blocks(format)) return INVALIDCALL;
    *to = surface_new(width, height, format);
    (*to)->usage = 1;
    return 0;
}
int w_IDirect3DDevice9_CreateDepthStencilSurface(struct device *d, uint32_t width, uint32_t height, uint32_t format, uint32_t samples,
                                                uint32_t quality, int discard, struct surface **to, void *share) {
    *to = surface_new(width, height, format);
    (*to)->usage = 2;
    return 0;
}
int w_IDirect3DDevice9_CreateOffscreenPlainSurface(struct device *d, uint32_t width, uint32_t height, uint32_t format, uint32_t pool,
                                                  struct surface **to, void *share) {
    if (!known_format(format)) return INVALIDCALL;
    struct surface *s = surface_new(width, height, format);
    s->bytes = calloc(rows_of(format, height) ?: 1, pitch_of(format, width) ?: 1);
    *to = s;
    return 0;
}

// ---- Copies between surfaces --------------------------------------------------

static bool drawn_to(const struct surface *s) { return s->usage & 3; }

// A two-dimensional texture of what a surface holds.
static id<MTLTexture> picture_of(struct device *d, struct surface *s) {
    if (drawn_to(s)) {
        id<MTLTexture> t = target_of(d, s);
        if (!s->texture) return t;
        return [[t newTextureViewWithPixelFormat:t.pixelFormat textureType:MTLTextureType2D levels:NSMakeRange(s->level, 1)
                                          slices:NSMakeRange(s->face, 1)] autorelease];
    }
    MTLTextureDescriptor *desc = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:metal_format(s->format)
        width:s->width height:s->height mipmapped:NO];
    MTLTextureSwizzleChannels swizzle;
    if (swizzle_of(s->format, &swizzle)) desc.swizzle = swizzle;
    id<MTLTexture> t = [[d->gpu newTextureWithDescriptor:desc] autorelease];
    uint32_t *made = convert(s->format, bytes_of(s), s->width, s->height);
    [t replaceRegion:MTLRegionMake2D(0, 0, s->width, s->height) mipmapLevel:0 withBytes:made ? (const void *)made : bytes_of(s)
         bytesPerRow:made ? s->width * 4 : pitch_of(s->format, s->width)];
    free(made);
    return t;
}
static rect whole(const struct surface *s, const rect *part) { return part ? *part : (rect){0, 0, s->width, s->height}; }

static int copy_surface(struct device *d, struct surface *from, const rect *from_part, struct surface *to, const rect *to_part, uint32_t filter) {
    if (!from || !to) return INVALIDCALL;
    rect f = whole(from, from_part), t = whole(to, to_part);
    int fw = f.right - f.left, fh = f.bottom - f.top, tw = t.right - t.left, th = t.bottom - t.top;
    if (fw <= 0 || fh <= 0 || tw <= 0 || th <= 0) return INVALIDCALL;
    if (!drawn_to(to)) {
        // Memory to memory.
        uint8_t *a = bytes_of(from), *b = bytes_of(to);
        if (!a || !b || from->format != to->format) return INVALIDCALL;
        int step = blocks(from->format) ? 4 : 1, unit = pitch_of(from->format, step);
        for (int y = 0; y < th; y += step) {
            int sy = f.top + (fh == th ? y : y * fh / th);
            uint8_t *row = b + (size_t)rows_of(to->format, t.top + y) * pitch_of(to->format, to->width) + (t.left ? pitch_of(to->format, t.left) : 0);
            const uint8_t *source = a + (size_t)rows_of(from->format, sy) * pitch_of(from->format, from->width) + (f.left ? pitch_of(from->format, f.left) : 0);
            if (fw == tw) memcpy(row, source, pitch_of(from->format, tw));
            else
                for (int x = 0; x < tw / step; x++) memcpy(row + x * unit, source + x * fw / tw * unit, unit);
        }
        if (to->texture) to->texture->changed = true;
        return 0;
    }
    @autoreleasepool {
        if (d->clear_color || d->clear_depth) pass(d);
        end_pass(d);
        if (!d->commands) d->commands = [[d->queue commandBuffer] retain];
        bool exact = fw == tw && fh == th;
        if (drawn_to(from) && exact && target_of(d, from).pixelFormat == target_of(d, to).pixelFormat) {
            id<MTLBlitCommandEncoder> blit = [d->commands blitCommandEncoder];
            [blit copyFromTexture:target_of(d, from) sourceSlice:slice_of(from) sourceLevel:mip_of(from) sourceOrigin:MTLOriginMake(f.left, f.top, 0)
                       sourceSize:MTLSizeMake(fw, fh, 1) toTexture:target_of(d, to) destinationSlice:slice_of(to) destinationLevel:mip_of(to)
                destinationOrigin:MTLOriginMake(t.left, t.top, 0)];
            [blit endEncoding];
            return 0;
        }
        if (to->usage & 2 || (from->usage & 2)) return INVALIDCALL;
        MTLRenderPipelineDescriptor *p = [[MTLRenderPipelineDescriptor new] autorelease];
        p.vertexFunction = helper(d, @"corner"), p.fragmentFunction = helper(d, @"stretch");
        p.colorAttachments[0].pixelFormat = target_of(d, to).pixelFormat;
        NSString *key = [NSString stringWithFormat:@"stretch %lu", (unsigned long)p.colorAttachments[0].pixelFormat];
        id<MTLRenderPipelineState> pipeline = d->pipelines[key];
        if (!pipeline) {
            NSError *error = nil;
            pipeline = [[d->gpu newRenderPipelineStateWithDescriptor:p error:&error] autorelease];
            if (!pipeline) return INVALIDCALL;
            d->pipelines[key] = pipeline;
        }
        MTLSamplerDescriptor *sd = [[MTLSamplerDescriptor new] autorelease];
        sd.minFilter = sd.magFilter = filter >= 2 ? MTLSamplerMinMagFilterLinear : MTLSamplerMinMagFilterNearest;
        id<MTLSamplerState> sampler = [[d->gpu newSamplerStateWithDescriptor:sd] autorelease];
        MTLRenderPassDescriptor *r = [MTLRenderPassDescriptor renderPassDescriptor];
        r.colorAttachments[0].texture = target_of(d, to);
        r.colorAttachments[0].slice = slice_of(to), r.colorAttachments[0].level = mip_of(to);
        r.colorAttachments[0].loadAction = MTLLoadActionLoad, r.colorAttachments[0].storeAction = MTLStoreActionStore;
        id<MTLTexture> picture = picture_of(d, from);
        id<MTLRenderCommandEncoder> e = [d->commands renderCommandEncoderWithDescriptor:r];
        [e setRenderPipelineState:pipeline];
        [e setViewport:(MTLViewport){t.left, t.top, tw, th, 0, 1}];
        float z = 0, part[4] = {(float)f.left / from->width, (float)f.top / from->height, (float)fw / from->width, (float)fh / from->height};
        [e setVertexBytes:&z length:sizeof z atIndex:0];
        [e setFragmentBytes:part length:sizeof part atIndex:0];
        [e setFragmentTexture:picture atIndex:0];
        [e setFragmentSamplerState:sampler atIndex:0];
        [e drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:3];
        [e endEncoding];
    }
    return 0;
}
int w_IDirect3DDevice9_StretchRect(struct device *d, struct surface *from, const rect *from_part, struct surface *to, const rect *to_part, uint32_t filter) {
    return copy_surface(d, from, from_part, to, to_part, filter);
}
int w_IDirect3DDevice9_UpdateSurface(struct device *d, struct surface *from, const rect *part, struct surface *to, const point *at) {
    if (!from || !to) return INVALIDCALL;
    rect f = whole(from, part), t = {at ? at->x : 0, at ? at->y : 0, 0, 0};
    t.right = t.left + f.right - f.left, t.bottom = t.top + f.bottom - f.top;
    return copy_surface(d, from, &f, to, &t, 1);
}
int w_IDirect3DDevice9_UpdateTexture(struct device *d, struct texture *from, struct texture *to) {
    if (!from || !to || from->format != to->format || from->shape != to->shape) return INVALIDCALL;
    // The levels of the source that are as large as those of the target.
    int skip = 0;
    while (skip < from->levels - 1 && level_size(from->width, skip) > to->width) skip++;
    for (int f = 0; f < (from->shape == CUBE ? 6 : 1); f++)
        for (int l = 0; l < to->levels && l + skip < from->levels; l++) {
            int w = level_size(to->width, l), h = level_size(to->height, l), deep = level_size(to->depth, l);
            if (to->bytes[slot_of(f, l)] && from->bytes[slot_of(f, l + skip)])
                memcpy(to->bytes[slot_of(f, l)], from->bytes[slot_of(f, l + skip)], (size_t)rows_of(to->format, h) * pitch_of(to->format, w) * deep);
        }
    to->changed = true;
    return 0;
}
int w_IDirect3DDevice9_ColorFill(struct device *d, struct surface *s, const rect *part, uint32_t color) {
    if (!s) return INVALIDCALL;
    rect r = whole(s, part);
    if (!drawn_to(s)) {
        uint8_t *bytes = bytes_of(s);
        int size = bytes_per(s->format);
        if (!bytes || (size != 4 && size != 2)) return INVALIDCALL;
        uint32_t v = size == 4 ? color : (color >> 8 & 0xf800) | (color >> 5 & 0x7e0) | (color >> 3 & 31);
        for (int y = r.top; y < r.bottom; y++)
            for (int x = r.left; x < r.right; x++) memcpy(bytes + (size_t)y * pitch_of(s->format, s->width) + x * size, &v, size);
        if (s->texture) s->texture->changed = true;
        return 0;
    }
    if (s->usage & 2) return INVALIDCALL;
    // Drawn as a clear of this surface alone.
    struct surface *color_was[4], *depth_was = d->depth;
    float c[4];
    argb(color, c);
    @autoreleasepool {
        if (d->clear_color || d->clear_depth) pass(d);
        end_pass(d);
        memcpy(color_was, d->color, sizeof color_was);
        memset(d->color, 0, sizeof d->color);
        d->color[0] = s, d->depth = NULL;
        clear_part(d, r, 1, c, 0, 0);
        end_pass(d);
        memcpy(d->color, color_was, sizeof color_was);
        d->depth = depth_was;
    }
    return 0;
}

// The pixels of what is drawn to, into memory.
static int read_back(struct device *d, struct surface *from, struct surface *to) {
    if (!from || !to || !bytes_of(to)) return INVALIDCALL;
    @autoreleasepool {
        id<MTLTexture> t = target_of(d, from);
        int width = from->width < to->width ? from->width : to->width, height = from->height < to->height ? from->height : to->height;
        int size = t.pixelFormat == MTLPixelFormatBGRA8Unorm ? 4 : bytes_per(from->format);
        NSUInteger pitch = (NSUInteger)width * size;
        id<MTLBuffer> read = [d->gpu newBufferWithLength:pitch * height options:MTLResourceStorageModeShared];
        if (d->clear_color || d->clear_depth) pass(d);
        end_pass(d);
        if (!d->commands) d->commands = [[d->queue commandBuffer] retain];
        id<MTLBlitCommandEncoder> blit = [d->commands blitCommandEncoder];
        [blit copyFromTexture:t sourceSlice:slice_of(from) sourceLevel:mip_of(from) sourceOrigin:MTLOriginMake(0, 0, 0)
                   sourceSize:MTLSizeMake(width, height, 1) toBuffer:read destinationOffset:0
               destinationBytesPerRow:pitch destinationBytesPerImage:pitch * height];
        [blit endEncoding];
        submit(d, true);
        for (int y = 0; y < height; y++) {
            uint8_t *row = bytes_of(to) + (size_t)y * pitch_of(to->format, to->width);
            const uint8_t *source = (const uint8_t *)read.contents + y * pitch;
            if (to->format == R5G6B5 && size == 4) {
                for (int x = 0; x < width; x++) {
                    uint32_t c = ((const uint32_t *)source)[x];
                    ((uint16_t *)row)[x] = (c >> 8 & 0xf800) | (c >> 5 & 0x7e0) | (c >> 3 & 31);
                }
            } else if (bytes_per(to->format) == size) {
                memcpy(row, source, pitch);
            }
        }
        [read release];
    }
    if (to->texture) to->texture->changed = true;
    return 0;
}
int w_IDirect3DDevice9_GetRenderTargetData(struct device *d, struct surface *from, struct surface *to) { return read_back(d, from, to); }
int w_IDirect3DDevice9_GetFrontBufferData(struct device *d, uint32_t chain, struct surface *to) { return read_back(d, d->back, to); }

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
#define TEXTURE_NAMES "QueryInterface", "AddRef", "Release", "GetDevice", "SetPrivateData", "GetPrivateData", "FreePrivateData", \
    "SetPriority", "GetPriority", "PreLoad", "GetType", "SetLOD", "GetLOD", "GetLevelCount", "SetAutoGenFilterType", \
    "GetAutoGenFilterType", "GenerateMipSubLevels", "GetLevelDesc"
static int make_texture(struct device *d, int shape, uint32_t width, uint32_t height, uint32_t depth, uint32_t levels, uint32_t usage,
                        uint32_t format, struct texture **to) {
    if (!width || !height || !depth || !known_format(format) || is_depth(format) || usage & 2 || (usage & 1 && (blocks(format) || shape == VOLUME))) {
        ONCE("a texture of format %u with usage %u is not implemented\n", format, usage);
        return INVALIDCALL;
    }
    static void **tables[3];
    static const char *const flat[] = {TEXTURE_NAMES, "GetSurfaceLevel", "LockRect", "UnlockRect", "AddDirtyRect"};
    static const char *const cube[] = {TEXTURE_NAMES, "GetCubeMapSurface", "LockRect", "UnlockRect", "AddDirtyRect"};
    static const char *const volume[] = {TEXTURE_NAMES, "GetVolumeLevel", "LockBox", "UnlockBox", "AddDirtyBox"};
    if (!tables[shape])
        tables[shape] = table_of(shape == CUBE ? "IDirect3DCubeTexture9" : shape == VOLUME ? "IDirect3DVolumeTexture9" : "IDirect3DTexture9",
                                 shape == CUBE ? cube : shape == VOLUME ? volume : flat, 22);
    struct texture *t = object_new(sizeof *t, TEXTURE, tables[shape]);
    t->width = width, t->height = height, t->depth = depth, t->format = format, t->shape = shape, t->usage = usage, t->changed = true;
    int most = 1;
    while ((width | height | depth) >> most) most++;
    // Levels below the first are not made of what is drawn to.
    t->levels = usage & 0x400 ? 1 : levels && levels < most ? levels : most;
    if (t->levels > 16) t->levels = 16;
    if (!(usage & 1))
        for (int f = 0; f < (shape == CUBE ? 6 : 1); f++)
            for (int l = 0; l < t->levels; l++)
                t->bytes[slot_of(f, l)] = calloc((size_t)rows_of(format, level_size(height, l)) * level_size(depth, l), pitch_of(format, level_size(width, l)));
    *to = t;
    return 0;
}
int w_IDirect3DDevice9_CreateTexture(struct device *d, uint32_t width, uint32_t height, uint32_t levels, uint32_t usage, uint32_t format,
                                    uint32_t pool, struct texture **to, void *share) {
    return make_texture(d, FLAT, width, height, 1, levels, usage, format, to);
}
int w_IDirect3DDevice9_CreateCubeTexture(struct device *d, uint32_t edge, uint32_t levels, uint32_t usage, uint32_t format, uint32_t pool,
                                        struct texture **to, void *share) {
    return make_texture(d, CUBE, edge, edge, 1, levels, usage, format, to);
}
int w_IDirect3DDevice9_CreateVolumeTexture(struct device *d, uint32_t width, uint32_t height, uint32_t depth, uint32_t levels, uint32_t usage,
                                          uint32_t format, uint32_t pool, struct texture **to, void *share) {
    return make_texture(d, VOLUME, width, height, depth, levels, usage, format, to);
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

// While a state block is recorded, what is set is noted.
static void note(struct device *d, const void *at, size_t size) {
    if (d->recording) memset(d->recording->set + ((const uint8_t *)at - (const uint8_t *)&d->s), 1, size);
}
#define SET(field, value) ((field) = (value), note(d, &(field), sizeof(field)))
#define SET_OBJECT(field, value) (HOLD(field, value), note(d, &(field), sizeof(field)))

int w_IDirect3DDevice9_SetRenderState(struct device *d, uint32_t n, uint32_t v) {
    if (n < 256) SET(d->s.states[n], v);
    return 0;
}
int w_IDirect3DDevice9_GetRenderState(struct device *d, uint32_t n, uint32_t *v) {
    *v = n < 256 ? d->s.states[n] : 0;
    return 0;
}
int w_IDirect3DDevice9_SetTextureStageState(struct device *d, uint32_t stage, uint32_t n, uint32_t v) {
    if (stage < 8 && n < 33) SET(d->s.stage[stage][n], v);
    return 0;
}
int w_IDirect3DDevice9_GetTextureStageState(struct device *d, uint32_t stage, uint32_t n, uint32_t *v) {
    *v = stage < 8 && n < 33 ? d->s.stage[stage][n] : 0;
    return 0;
}
int w_IDirect3DDevice9_SetSamplerState(struct device *d, uint32_t n, uint32_t what, uint32_t v) {
    if (n < 16 && what < 14) SET(d->s.sampler[n][what], v);
    return 0;
}
int w_IDirect3DDevice9_GetSamplerState(struct device *d, uint32_t n, uint32_t what, uint32_t *v) {
    *v = n < 16 && what < 14 ? d->s.sampler[n][what] : 0;
    return 0;
}
static matrix *transform(struct device *d, uint32_t which) {
    static matrix unused;
    return which == 2 ? &d->s.view : which == 3 ? &d->s.projection : which == 256 ? &d->s.world
        : which >= 16 && which < 24 ? &d->s.texture_matrix[which - 16]
        : which > 256 && which < 512 ? &d->s.blended[which - 257] : &unused;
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
static void set_transform(struct device *d, uint32_t which, matrix m) {
    matrix *to = transform(d, which);
    *to = m;
    if ((uint8_t *)to >= (uint8_t *)&d->s && (uint8_t *)to < (uint8_t *)(&d->s + 1)) note(d, to, sizeof *to);
}
int w_IDirect3DDevice9_SetTransform(struct device *d, uint32_t which, const matrix *m) {
    set_transform(d, which, *m);
    return 0;
}
int w_IDirect3DDevice9_GetTransform(struct device *d, uint32_t which, matrix *m) {
    *m = *transform(d, which);
    return 0;
}
int w_IDirect3DDevice9_MultiplyTransform(struct device *d, uint32_t which, const matrix *m) {
    set_transform(d, which, times(m, transform(d, which)));
    return 0;
}
int w_IDirect3DDevice9_SetViewport(struct device *d, const void *v) {
    memcpy(&d->s.viewport, v, sizeof d->s.viewport);
    note(d, &d->s.viewport, sizeof d->s.viewport);
    return 0;
}
int w_IDirect3DDevice9_GetViewport(struct device *d, void *v) {
    memcpy(v, &d->s.viewport, sizeof d->s.viewport);
    return 0;
}
int w_IDirect3DDevice9_SetScissorRect(struct device *d, const rect *r) {
    SET(d->s.scissor, *r);
    return 0;
}
int w_IDirect3DDevice9_GetScissorRect(struct device *d, rect *r) {
    *r = d->s.scissor;
    return 0;
}
int w_IDirect3DDevice9_SetMaterial(struct device *d, const float *m) {
    memcpy(d->s.material, m, sizeof d->s.material);
    note(d, d->s.material, sizeof d->s.material);
    return 0;
}
int w_IDirect3DDevice9_GetMaterial(struct device *d, float *m) {
    memcpy(m, d->s.material, sizeof d->s.material);
    return 0;
}
_Static_assert(sizeof(struct light) == 104, "D3DLIGHT9");
int w_IDirect3DDevice9_SetLight(struct device *d, uint32_t n, const struct light *light) {
    if (n >= 32 || !light) return INVALIDCALL;
    SET(d->s.lights[n], *light);
    return 0;
}
int w_IDirect3DDevice9_GetLight(struct device *d, uint32_t n, struct light *light) {
    if (n >= 32 || !d->s.lights[n].type) return INVALIDCALL;
    *light = d->s.lights[n];
    return 0;
}
int w_IDirect3DDevice9_LightEnable(struct device *d, uint32_t n, int on) {
    if (n >= 32) return INVALIDCALL;
    // A light never set is white, shining along z.
    if (!d->s.lights[n].type) SET(d->s.lights[n], ((struct light){3, {1, 1, 1, 0}, .direction = {0, 0, 1}}));
    SET(d->s.lit[n], on != 0);
    return 0;
}
int w_IDirect3DDevice9_GetLightEnable(struct device *d, uint32_t n, int *on) {
    if (n >= 32 || !d->s.lights[n].type) return INVALIDCALL;
    *on = d->s.lit[n];
    return 0;
}
int w_IDirect3DDevice9_SetClipPlane(struct device *d, uint32_t n, const float *plane) {
    if (n >= 6) return INVALIDCALL;
    memcpy(d->s.clip[n], plane, 16);
    note(d, d->s.clip[n], 16);
    return 0;
}
int w_IDirect3DDevice9_GetClipPlane(struct device *d, uint32_t n, float *plane) {
    if (n >= 6) return INVALIDCALL;
    memcpy(plane, d->s.clip[n], 16);
    return 0;
}
int w_IDirect3DDevice9_SetTexture(struct device *d, uint32_t n, struct texture *t) {
    if (n < 16) SET_OBJECT(d->s.textures[n], t);
    return 0;
}
int w_IDirect3DDevice9_GetTexture(struct device *d, uint32_t n, struct texture **t) {
    give(t, n < 16 ? d->s.textures[n] : NULL);
    return 0;
}
int w_IDirect3DDevice9_SetStreamSource(struct device *d, uint32_t n, struct buffer *b, uint32_t offset, uint32_t stride) {
    if (n >= 16) return INVALIDCALL;
    SET_OBJECT(d->s.buffers[n], b);
    d->streams[n].offset = offset, d->streams[n].stride = stride;
    if (d->recording) d->recording->stream_set[n] = true;
    return 0;
}
int w_IDirect3DDevice9_GetStreamSource(struct device *d, uint32_t n, struct buffer **b, uint32_t *offset, uint32_t *stride) {
    if (n >= 16) return INVALIDCALL;
    give(b, d->s.buffers[n]);
    *offset = d->streams[n].offset, *stride = d->streams[n].stride;
    return 0;
}
int w_IDirect3DDevice9_SetStreamSourceFreq(struct device *d, uint32_t n, uint32_t v) {
    if (n >= 16) return INVALIDCALL;
    d->streams[n].frequency = v;
    if (d->recording) d->recording->stream_set[n] = true;
    return 0;
}
int w_IDirect3DDevice9_GetStreamSourceFreq(struct device *d, uint32_t n, uint32_t *v) {
    if (n >= 16) return INVALIDCALL;
    *v = d->streams[n].frequency;
    return 0;
}
int w_IDirect3DDevice9_SetIndices(struct device *d, struct buffer *b) {
    SET_OBJECT(d->s.indices, b);
    return 0;
}
int w_IDirect3DDevice9_GetIndices(struct device *d, struct buffer **b) {
    give(b, d->s.indices);
    return 0;
}
int w_IDirect3DDevice9_SetFVF(struct device *d, uint32_t fvf) {
    SET(d->s.fvf, fvf);
    if (fvf) SET_OBJECT(d->s.declaration, NULL);
    return 0;
}
int w_IDirect3DDevice9_GetFVF(struct device *d, uint32_t *fvf) {
    *fvf = d->s.fvf;
    return 0;
}
int w_IDirect3DDevice9_SetVertexDeclaration(struct device *d, struct declaration *v) {
    SET_OBJECT(d->s.declaration, v);
    if (v) SET(d->s.fvf, 0);
    return 0;
}
int w_IDirect3DDevice9_GetVertexDeclaration(struct device *d, struct declaration **to) {
    give(to, d->s.declaration);
    return 0;
}
int w_IDirect3DDevice9_SetVertexShader(struct device *d, struct shader *s) {
    SET_OBJECT(d->s.vs, s);
    return 0;
}
int w_IDirect3DDevice9_SetPixelShader(struct device *d, struct shader *s) {
    SET_OBJECT(d->s.ps, s);
    return 0;
}
int w_IDirect3DDevice9_GetVertexShader(struct device *d, struct shader **to) {
    give(to, d->s.vs);
    return 0;
}
int w_IDirect3DDevice9_GetPixelShader(struct device *d, struct shader **to) {
    give(to, d->s.ps);
    return 0;
}

// Constants: four numbers each, but for booleans.
#define CONSTANTS(name, field, type, room, width) \
    int w_IDirect3DDevice9_Set##name(struct device *d, uint32_t start, const type *v, uint32_t count) { \
        if (start >= room || count > room - start) return INVALIDCALL; \
        memcpy(&d->s.field[start], v, (size_t)count * 4 * width); \
        note(d, &d->s.field[start], (size_t)count * 4 * width); \
        return 0; \
    } \
    int w_IDirect3DDevice9_Get##name(struct device *d, uint32_t start, type *v, uint32_t count) { \
        if (start >= room || count > room - start) return INVALIDCALL; \
        memcpy(v, &d->s.field[start], (size_t)count * 4 * width); \
        return 0; \
    }
CONSTANTS(VertexShaderConstantF, vs_constants, float, 256, 4)
CONSTANTS(PixelShaderConstantF, ps_constants, float, 224, 4)
CONSTANTS(VertexShaderConstantI, vs_integers, int, 16, 4)
CONSTANTS(PixelShaderConstantI, ps_integers, int, 16, 4)
CONSTANTS(VertexShaderConstantB, vs_booleans, int, 16, 1)
CONSTANTS(PixelShaderConstantB, ps_booleans, int, 16, 1)

// ---- State blocks ---------------------------------------------------------------

static struct stateblock *block_new(void) {
    static void **table;
    static const char *const names[] = {"QueryInterface", "AddRef", "Release", "GetDevice", "Capture", "Apply"};
    if (!table) table = table_of("IDirect3DStateBlock9", names, 6);
    return object_new(sizeof(struct stateblock), STATEBLOCK, table);
}
// Copy what the block sets from one state to the other.
static void carry(struct stateblock *b, struct state *to, struct state *from) {
    for (size_t i = 0; i < OBJECTS_AT; i++)
        if (b->set[i]) ((uint8_t *)to)[i] = ((const uint8_t *)from)[i];
    for (size_t i = 0; i < OBJECTS; i++)
        if (b->set[OBJECTS_AT + i * sizeof(void *)]) hold(&objects_of(to)[i], objects_of(from)[i]);
}
int w_IDirect3DStateBlock9_Capture(struct stateblock *b) {
    struct device *d = current_device;
    carry(b, &b->values, &d->s);
    for (int i = 0; i < 16; i++)
        if (b->stream_set[i])
            b->streams[i][0] = d->streams[i].offset, b->streams[i][1] = d->streams[i].stride, b->streams[i][2] = d->streams[i].frequency;
    return 0;
}
int w_IDirect3DStateBlock9_Apply(struct stateblock *b) {
    struct device *d = current_device;
    carry(b, &d->s, &b->values);
    for (int i = 0; i < 16; i++)
        if (b->stream_set[i]) d->streams[i] = (struct stream){NULL, b->streams[i][0], b->streams[i][1], b->streams[i][2]};
    return 0;
}
// All of the state, of pixels or of vertices.
int w_IDirect3DDevice9_CreateStateBlock(struct device *d, uint32_t type, struct stateblock **to) {
    struct stateblock *b = block_new();
#define MARK(field) memset(b->set + offsetof(struct state, field), 1, sizeof d->s.field)
    if (type == 1) {
        memset(b->set, 1, sizeof b->set);
        memset(b->stream_set, 1, sizeof b->stream_set);
    } else {
        MARK(states), MARK(stage), MARK(sampler);
        if (type == 2) MARK(ps), MARK(ps_constants), MARK(ps_integers), MARK(ps_booleans);
        else MARK(vs), MARK(vs_constants), MARK(vs_integers), MARK(vs_booleans), MARK(fvf), MARK(declaration), MARK(lights), MARK(lit);
    }
    w_IDirect3DStateBlock9_Capture(b);
    *to = b;
    return 0;
}
// What is set while recording is not to take effect.
static struct state before_recording;
static struct stream streams_before[16];
int w_IDirect3DDevice9_BeginStateBlock(struct device *d) {
    if (d->recording) return INVALIDCALL;
    d->recording = block_new();
    before_recording = d->s;
    memcpy(streams_before, d->streams, sizeof streams_before);
    for (size_t i = 0; i < OBJECTS; i++)
        if (objects_of(&d->s)[i]) objects_of(&d->s)[i]->refs++;
    return 0;
}
int w_IDirect3DDevice9_EndStateBlock(struct device *d, struct stateblock **to) {
    if (!d->recording) return INVALIDCALL;
    struct stateblock *b = d->recording;
    d->recording = NULL;
    w_IDirect3DStateBlock9_Capture(b);
    for (size_t i = 0; i < OBJECTS; i++) w_d3d9_Release(objects_of(&d->s)[i]);
    d->s = before_recording;
    memcpy(d->streams, streams_before, sizeof streams_before);
    *to = b;
    return 0;
}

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
// AdapterOrdinal, DeviceType, hFocusWindow (a pointer) and BehaviorFlags.
int w_IDirect3DDevice9_GetCreationParameters(struct device *d, uint32_t *to) {
    memset(to, 0, 24);
    to[1] = 1;
    memcpy(to + 2, &d->window, 8);
    to[4] = 0x40;
    return 0;
}
int w_IDirect3DDevice9_ShowCursor(struct device *d, int show) { return 1; }
void w_IDirect3DDevice9_SetCursorPosition(struct device *d, int x, int y, uint32_t flags) {}
// A cursor of its own is not shown: the program's window keeps the system's.
int w_IDirect3DDevice9_SetCursorProperties(struct device *d, uint32_t x, uint32_t y, struct surface *s) { return 0; }
// The ramp is of the whole screen: D3DGAMMARAMP, 256 values each of red, green
// and blue. It is taken away while another program is in front, and macOS takes
// it away when this one ends.
static uint16_t gamma_ramp[768];
static bool gamma_set;
static void apply_gamma(void) {
    if (!gamma_set || getenv("BINLIFT_HIDDEN")) return;
    CGGammaValue table[3][256];
    for (int c = 0; c < 3; c++)
        for (int i = 0; i < 256; i++) table[c][i] = gamma_ramp[c * 256 + i] / 65535.0f;
    CGSetDisplayTransferByTable(CGMainDisplayID(), 256, table[0], table[1], table[2]);
}
void w_IDirect3DDevice9_SetGammaRamp(struct device *d, uint32_t chain, uint32_t flags, const void *ramp) {
    static bool watching;
    if (!watching) {
        watching = true;
        NSNotificationCenter *center = NSNotificationCenter.defaultCenter;
        [center addObserverForName:@"NSApplicationDidResignActiveNotification" object:nil queue:nil
                        usingBlock:^(NSNotification *n) { if (gamma_set) CGDisplayRestoreColorSyncSettings(); }];
        [center addObserverForName:@"NSApplicationDidBecomeActiveNotification" object:nil queue:nil
                        usingBlock:^(NSNotification *n) { apply_gamma(); }];
    }
    memcpy(gamma_ramp, ramp, sizeof gamma_ramp);
    gamma_set = true;
    apply_gamma();
}
int w_IDirect3DDevice9_GetGammaRamp(struct device *d, uint32_t chain, uint16_t *ramp) {
    for (int i = 0; i < 768; i++) ramp[i] = gamma_set ? gamma_ramp[i] : (i & 255) * 257;
    return 0;
}
int w_IDirect3DDevice9_SetDialogBoxMode(struct device *d, int on) { return 0; }
int w_IDirect3DDevice9_SetSoftwareVertexProcessing(struct device *d, int on) { return 0; }
int w_IDirect3DDevice9_GetSoftwareVertexProcessing(struct device *d) { return 0; }
int w_IDirect3DDevice9_SetNPatchMode(struct device *d, float segments) { return 0; }
int w_IDirect3DDevice9_GetNPatchMode(struct device *d) { return 0; }
// Textures with palettes are not offered, so a palette changes nothing.
int w_IDirect3DDevice9_SetPaletteEntries(struct device *d, uint32_t n, const void *entries) {
    if (!d->palettes) d->palettes = [NSMutableDictionary new];
    @autoreleasepool { d->palettes[@(n)] = [NSData dataWithBytes:entries length:1024]; }
    return 0;
}
int w_IDirect3DDevice9_GetPaletteEntries(struct device *d, uint32_t n, void *entries) {
    @autoreleasepool {
        NSData *data = d->palettes[@(n)];
        if (!data) return INVALIDCALL;
        memcpy(entries, data.bytes, 1024);
    }
    return 0;
}
int w_IDirect3DDevice9_SetCurrentTexturePalette(struct device *d, uint32_t n) { return d->palette = n, 0; }
int w_IDirect3DDevice9_GetCurrentTexturePalette(struct device *d, uint32_t *to) { return *to = d->palette, 0; }
int w_IDirect3DDevice9_SetClipStatus(struct device *d, const uint32_t *status) {
    memcpy(d->s.clip_status, status, 8);
    return 0;
}
int w_IDirect3DDevice9_GetClipStatus(struct device *d, uint32_t *status) {
    memcpy(status, d->s.clip_status, 8);
    return 0;
}
int w_IDirect3DDevice9_ValidateDevice(struct device *d, uint32_t *passes) {
    *passes = 1;
    return 0;
}
int w_IDirect3DDevice9_GetRasterStatus(struct device *d, uint32_t chain, uint32_t *to) {
    to[0] = 1, to[1] = 0;
    return 0;
}

// The one swap chain that there is.
int w_IDirect3DDevice9_GetNumberOfSwapChains(struct device *d) { return 1; }
static void **chain_table(void) {
    static void **table;
    static const char *const names[] = {"QueryInterface", "AddRef", "Release", "Present", "GetFrontBufferData", "GetBackBuffer",
        "GetRasterStatus", "GetDisplayMode", "GetDevice", "GetPresentParameters"};
    if (!table) table = table_of("IDirect3DSwapChain9", names, 10);
    return table;
}
int w_IDirect3DDevice9_CreateAdditionalSwapChain(struct device *d, struct present *p, struct swapchain **to) {
    int width = p->width, height = p->height;
    if (!width || !height) {
        rect area = {0};
        w_GetClientRect(p->window ?: d->window, &area);
        width = area.right ?: 1, height = area.bottom ?: 1;
        p->width = width, p->height = height;
    }
    struct surface *back;
    int r = w_IDirect3DDevice9_CreateRenderTarget(d, width, height, d->back->format, 0, 0, 0, &back, NULL);
    if (r) return r;
    struct swapchain *c = object_new(sizeof *c, SWAPCHAIN, chain_table());
    c->device = d, c->back = back, c->present = *p;
    give(to, c);
    c->o.refs--;
    return 0;
}
int w_IDirect3DDevice9_GetSwapChain(struct device *d, uint32_t n, struct swapchain **to) {
    if (n) return INVALIDCALL;
    if (!d->chain) {
        d->chain = object_new(sizeof *d->chain, SWAPCHAIN, chain_table());
        d->chain->device = d;
    }
    give(to, d->chain);
    return 0;
}
int w_IDirect3DSwapChain9_Present(struct swapchain *c, const rect *from, const rect *to, handle window, const void *dirty, uint32_t flags) {
    struct device *d = c->device;
    if (!c->back) return w_IDirect3DDevice9_Present(d, from, to, window, dirty);
    // The chain's picture stands in for the device's while it is shown.
    submit(d, false);
    struct surface *back = d->back;
    struct present present = d->present;
    d->back = c->back, d->present = c->present;
    int r = w_IDirect3DDevice9_Present(d, from, to, window ?: c->present.window, dirty);
    submit(d, false);
    d->back = back, d->present = present;
    return r;
}
int w_IDirect3DSwapChain9_GetFrontBufferData(struct swapchain *c, struct surface *to) { return read_back(c->device, c->back ?: c->device->back, to); }
int w_IDirect3DSwapChain9_GetBackBuffer(struct swapchain *c, uint32_t n, uint32_t type, struct surface **to) {
    give(to, c->back ?: c->device->back);
    return 0;
}
int w_IDirect3DSwapChain9_GetRasterStatus(struct swapchain *c, uint32_t *to) { return w_IDirect3DDevice9_GetRasterStatus(c->device, 0, to); }
int w_IDirect3DSwapChain9_GetDisplayMode(struct swapchain *c, uint32_t *to) {
    mode(to);
    return 0;
}
int w_IDirect3DSwapChain9_GetPresentParameters(struct swapchain *c, struct present *to) {
    *to = c->back ? c->present : c->device->present;
    return 0;
}

// Queries of events, which have always passed; others are not offered.
int w_IDirect3DDevice9_CreateQuery(struct device *d, uint32_t type, struct query **to) {
    static void **table;
    static const char *const names[] = {"QueryInterface", "AddRef", "Release", "GetDevice", "GetType", "GetDataSize", "Issue", "GetData"};
    if (type != 8) return NOTAVAILABLE;
    if (!to) return 0;
    if (!table) table = table_of("IDirect3DQuery9", names, 8);
    *to = object_new(sizeof **to, QUERY, table);
    (*to)->type = type;
    return 0;
}
int w_IDirect3DQuery9_GetType(struct query *q) { return q->type; }
int w_IDirect3DQuery9_GetDataSize(struct query *q) { return 4; }
int w_IDirect3DQuery9_Issue(struct query *q, uint32_t flags) { return 0; }
int w_IDirect3DQuery9_GetData(struct query *q, int *data, uint32_t size, uint32_t flags) {
    if (data && size >= 4) *data = 1;
    return 0;
}

// ---- What every resource answers ----------------------------------------------

static int resource_type(struct object *o) {
    if (o->type == SURFACE) return 1;
    if (o->type == BUFFER) return ((struct buffer *)o)->format ? 7 : 6;
    return ((struct texture *)o)->shape == CUBE ? 5 : ((struct texture *)o)->shape == VOLUME ? 4 : 3;
}
static int device_of(void *to) {
    give(to, current_device);
    return 0;
}
static int set_private(struct object *o, const uint32_t *id, const void *data, uint32_t size, uint32_t flags) {
    if (!private_data) private_data = [NSMutableDictionary new];
    // An interface (flag 1) is given as the pointer itself.
    @autoreleasepool {
        private_data[key_of(o, id)] = flags & 1 ? [NSData dataWithBytes:&data length:size < 8 ? size : 8] : [NSData dataWithBytes:data length:size];
    }
    return 0;
}
static int get_private(struct object *o, const uint32_t *id, void *to, uint32_t *size) {
    @autoreleasepool {
        NSData *data = private_data[key_of(o, id)];
        if (!data) return NOTFOUND;
        uint32_t room = *size;
        *size = data.length;
        if (!to) return 0;
        if (room < data.length) return 0x887602bb;   // more data
        memcpy(to, data.bytes, data.length);
    }
    return 0;
}
static int free_private(struct object *o, const uint32_t *id) {
    @autoreleasepool { [private_data removeObjectForKey:key_of(o, id)]; }
    return 0;
}
#define ANY_RESOURCE(I) \
    int w_##I##_GetDevice(struct object *o, void *to) { return device_of(to); } \
    int w_##I##_SetPrivateData(struct object *o, const uint32_t *id, const void *data, uint32_t size, uint32_t flags) { return set_private(o, id, data, size, flags); } \
    int w_##I##_GetPrivateData(struct object *o, const uint32_t *id, void *to, uint32_t *size) { return get_private(o, id, to, size); } \
    int w_##I##_FreePrivateData(struct object *o, const uint32_t *id) { return free_private(o, id); } \
    int w_##I##_SetPriority(struct object *o, uint32_t v) { return 0; } \
    int w_##I##_GetPriority(struct object *o) { return 0; } \
    int w_##I##_PreLoad(struct object *o) { return 0; } \
    int w_##I##_GetType(struct object *o) { return resource_type(o); }
ANY_RESOURCE(IDirect3DVertexBuffer9)
ANY_RESOURCE(IDirect3DIndexBuffer9)
ANY_RESOURCE(IDirect3DTexture9)
ANY_RESOURCE(IDirect3DCubeTexture9)
ANY_RESOURCE(IDirect3DVolumeTexture9)
ANY_RESOURCE(IDirect3DSurface9)
int w_IDirect3DVertexDeclaration9_GetDevice(struct object *o, void *to) { return device_of(to); }
int w_IDirect3DVertexShader9_GetDevice(struct object *o, void *to) { return device_of(to); }
int w_IDirect3DPixelShader9_GetDevice(struct object *o, void *to) { return device_of(to); }
int w_IDirect3DStateBlock9_GetDevice(struct object *o, void *to) { return device_of(to); }
int w_IDirect3DQuery9_GetDevice(struct object *o, void *to) { return device_of(to); }
int w_IDirect3DSwapChain9_GetDevice(struct object *o, void *to) { return device_of(to); }
int w_IDirect3DSurface9_GetContainer(struct surface *s, const void *iid, struct object **to) {
    give(to, s->texture ? (void *)s->texture : (void *)current_device);
    return 0;
}
// What a texture alone answers.
#define ANY_TEXTURE(I) \
    int w_##I##_SetLOD(struct texture *t, uint32_t lod) { uint32_t old = t->lod; t->lod = lod; return old; } \
    int w_##I##_GetLOD(struct texture *t) { return t->lod; } \
    int w_##I##_SetAutoGenFilterType(struct texture *t, uint32_t type) { return 0; } \
    int w_##I##_GetAutoGenFilterType(struct texture *t) { return 2; } \
    int w_##I##_GenerateMipSubLevels(struct texture *t) { return 0; }
ANY_TEXTURE(IDirect3DTexture9)
ANY_TEXTURE(IDirect3DCubeTexture9)
ANY_TEXTURE(IDirect3DVolumeTexture9)
int w_IDirect3DTexture9_AddDirtyRect(struct texture *t, const rect *r) {
    t->changed = true;
    return 0;
}
int w_IDirect3DCubeTexture9_AddDirtyRect(struct texture *t, uint32_t face, const rect *r) {
    t->changed = true;
    return 0;
}
int w_IDirect3DVolumeTexture9_AddDirtyBox(struct texture *t, const void *box) {
    t->changed = true;
    return 0;
}

// ---- Drawing --------------------------------------------------------------------

// Where the vertices keep one of their attributes, and by what Metal's reading
// of it is multiplied.
struct slot { uint8_t stream; uint16_t offset; MTLVertexFormat format; float scale; };
struct layout { struct slot at[17]; bool transformed; };

static void layout_of_fvf(uint32_t fvf, struct layout *l) {
    uint32_t position = fvf & 0x400e, offset = 0;
    l->transformed = position == 4;
    l->at[0] = (struct slot){0, 0, l->transformed ? MTLVertexFormatFloat4 : MTLVertexFormatFloat3, 1};
    offset = l->transformed || position == 0x4002 ? 16 : position >= 6 ? 12 + 4 * ((position - 4) / 2) : 12;
    // Blend weights follow the position in some formats, and the last of them
    // may be the numbers of the matrices instead.
    if (position >= 6 && position <= 14) {
        int weights = (position - 4) / 2;
        if (fvf & 0x9000) {
            weights--;
            l->at[13] = fvf & 0x1000 ? (struct slot){0, offset - 4, MTLVertexFormatUChar4Normalized, 255}
                                    : (struct slot){0, offset - 4, MTLVertexFormatUChar4Normalized_BGRA, 1};
        }
        static const MTLVertexFormat formats[] = {MTLVertexFormatFloat, MTLVertexFormatFloat2, MTLVertexFormatFloat3, MTLVertexFormatFloat4};
        if (weights) l->at[12] = (struct slot){0, 12, formats[(weights < 4 ? weights : 4) - 1], 1};
    }
    if (fvf & 0x10) l->at[1] = (struct slot){0, offset, MTLVertexFormatFloat3, 1}, offset += 12;
    if (fvf & 0x20) l->at[16] = (struct slot){0, offset, MTLVertexFormatFloat, 1}, offset += 4;
    if (fvf & 0x40) l->at[2] = (struct slot){0, offset, MTLVertexFormatUChar4Normalized_BGRA, 1}, offset += 4;
    if (fvf & 0x80) l->at[3] = (struct slot){0, offset, MTLVertexFormatUChar4Normalized_BGRA, 1}, offset += 4;
    for (int i = 0; i < (fvf >> 8 & 15) && i < 8; i++) {
        static const int sizes[] = {2, 3, 4, 1};
        static const MTLVertexFormat formats[] = {MTLVertexFormatFloat2, MTLVertexFormatFloat3, MTLVertexFormatFloat4, MTLVertexFormatFloat};
        int code = fvf >> (16 + 2 * i) & 3;
        l->at[4 + i] = (struct slot){0, offset, formats[code], 1}, offset += 4 * sizes[code];
    }
}

static MTLVertexFormat format_of(int type, float *scale) {
    *scale = 1;
    switch (type) {
    case 0: return MTLVertexFormatFloat;
    case 1: return MTLVertexFormatFloat2;
    case 2: return MTLVertexFormatFloat3;
    case 3: return MTLVertexFormatFloat4;
    case 4: return MTLVertexFormatUChar4Normalized_BGRA;
    // Whole numbers, read as fractions and scaled back.
    case 5: *scale = 255; return MTLVertexFormatUChar4Normalized;
    case 6: *scale = 32767; return MTLVertexFormatShort2Normalized;
    case 7: *scale = 32767; return MTLVertexFormatShort4Normalized;
    case 8: return MTLVertexFormatUChar4Normalized;
    case 9: return MTLVertexFormatShort2Normalized;
    case 10: return MTLVertexFormatShort4Normalized;
    case 11: return MTLVertexFormatUShort2Normalized;
    case 12: return MTLVertexFormatUShort4Normalized;
    case 13: *scale = 1023; return MTLVertexFormatUInt1010102Normalized;
    case 14: return MTLVertexFormatInt1010102Normalized;
    case 15: return MTLVertexFormatHalf2;
    case 16: return MTLVertexFormatHalf4;
    default: return MTLVertexFormatInvalid;
    }
}
static void layout_of_declaration(const struct declaration *v, struct layout *l) {
    for (int i = 0; i < v->count; i++) {
        const struct element *e = &v->elements[i];
        int at = attribute_of(e->usage, e->index);
        float scale;
        MTLVertexFormat f = format_of(e->type, &scale);
        if (f == MTLVertexFormatInvalid) ONCE("vertex data of type %d is not implemented\n", e->type);
        if (at < 0 || f == MTLVertexFormatInvalid || e->stream >= 16) continue;
        l->at[at] = (struct slot){e->stream, e->offset, f, scale};
        if (e->usage == 9) l->transformed = true;
    }
}

// The stages that stand in for shaders a program does not set.
// What the fixed vertex function is given.
struct fixed_uniforms {
    matrix wvp, wv, world, texture[8];
    float viewport[4], half[2];
    int transformed, lighting;
    float diffuse[4], ambient[4], emissive[4], specular[4], global[4];
    // Whether each colour comes from the material, or a colour of the vertex.
    int diffuse_from, ambient_from, emissive_from, lights;
    // Of each stage: the coordinates it takes, what generates them, how many
    // the transform gives, and how many the vertices have.
    int coordinates[8][4];
    // Power of the highlight, whether there is one, and the kind of fog that
    // the vertices carry; start, end and density of fog.
    float power;
    // Blend: how many matrices to a vertex, and 0x100 if the vertex says which.
    int highlight, fog, blend;
    float fog_range[4], camera[4];
};
struct fixed_light { float diffuse[4], specular[4], ambient[4], position[4], direction[4], attenuation[4], cone[4]; };

static NSString *fixed_vertex(void) {
    return @"#include <metal_stdlib>\nusing namespace metal;\n" VARYINGS
    "struct In { float4 a0 [[attribute(0)]]; float4 a1 [[attribute(1)]]; float4 a2 [[attribute(2)]]; float4 a3 [[attribute(3)]];\n"
    " float4 a4 [[attribute(4)]]; float4 a5 [[attribute(5)]]; float4 a6 [[attribute(6)]]; float4 a7 [[attribute(7)]];\n"
    " float4 a8 [[attribute(8)]]; float4 a9 [[attribute(9)]]; float4 a10 [[attribute(10)]]; float4 a11 [[attribute(11)]];\n"
    " float4 a12 [[attribute(12)]]; float4 a13 [[attribute(13)]]; };\n"
    "struct U { float4x4 wvp, wv, world, texture[8]; float4 viewport; float2 half_pixel; int transformed, lighting;\n"
    " float4 diffuse, ambient, emissive, specular, global; int diffuse_from, ambient_from, emissive_from, lights; int4 coordinates[8];\n"
    " float power; int highlight, fog, blend; float4 fog_range, camera; };\n"
    "struct L { float4 diffuse, specular, ambient, position, direction, attenuation, cone; };\n"
    "static float4 source(int from, float4 material, float4 one, float4 two) { return from == 1 ? one : from == 2 ? two : material; }\n"
    "vertex V shade(In v [[stage_in]], constant U &u [[buffer(19)]], constant L *lights [[buffer(20)]], constant float *scale [[buffer(21)]],\n"
    "               constant float4x4 *world [[buffer(24)]]) {\n"
    "  V out = {}; out.size = 1; out.fog = 1;\n"
    "  float3 position = v.a0.xyz * scale[0], normal = v.a1.xyz * scale[1];\n"
    "  float4 given[8] = { v.a4 * scale[4], v.a5 * scale[5], v.a6 * scale[6], v.a7 * scale[7], v.a8 * scale[8], v.a9 * scale[9], v.a10 * scale[10], v.a11 * scale[11] };\n"
    "  out.color0 = v.a2; out.color1 = v.a3;\n"
    // The vertex is taken to the world here, and the matrices that follow
    // start from there.
    "  if (u.blend && !u.transformed) {\n"
    "    int count = u.blend & 0xff;\n"
    "    float4 weight = v.a12 * scale[12], which = v.a13 * scale[13], at = 0, towards = 0;\n"
    "    float left = 1;\n"
    "    for (int i = 0; i < count; i++) {\n"
    "      float w = i == count - 1 ? left : weight[i];\n"
    "      int m = u.blend & 0x100 ? clamp(int(rint(which[i])), 0, 255) : i;\n"
    "      at += w * (world[m] * float4(position, 1)); towards += w * (world[m] * float4(normal, 0));\n"
    "      left -= w;\n"
    "    }\n"
    "    position = at.xyz; normal = towards.xyz;\n"
    "  }\n"
    "  float3 eye = (u.wv * float4(position, 1)).xyz, facing = (u.wv * float4(normal, 0)).xyz;\n"
    "  facing = dot(facing, facing) > 0 ? normalize(facing) : facing;\n"
    "  float4 t[8];\n"
    "  for (int i = 0; i < 8; i++) {\n"
    "    int4 s = u.coordinates[i];\n"
    "    float4 c = given[s.x & 7];\n"
    "    if (s.y == 1) c = float4(facing, 1);\n"
    "    else if (s.y == 2) c = float4(eye, 1);\n"
    "    else if (s.y == 3) c = float4(reflect(dot(eye, eye) > 0 ? normalize(eye) : eye, facing), 1);\n"
    "    else if (s.y == 4) { float3 r = reflect(normalize(eye), facing); r.z -= 1; c = float4(r.xy / (2 * length(r)) + 0.5, 0, 1); }\n"
    "    if (s.z && !u.transformed) {\n"
    "      if (!s.y && s.w == 1) c = float4(c.x, 1, 0, 0);\n"
    "      else if (!s.y && s.w == 2) c = float4(c.xy, 1, 0);\n"
    "      else if (!s.y && s.w == 3) c = float4(c.xyz, 1);\n"
    "      c = u.texture[i] * c;\n"
    "    }\n"
    "    t[i] = c;\n"
    "  }\n"
    "  out.t0 = t[0]; out.t1 = t[1]; out.t2 = t[2]; out.t3 = t[3]; out.t4 = t[4]; out.t5 = t[5]; out.t6 = t[6]; out.t7 = t[7];\n"
    "  if (u.transformed) {\n"
    "    float w = v.a0.w != 0 ? 1 / v.a0.w : 1;\n"
    "    float2 p = (v.a0.xy + 0.5 - u.viewport.xy) / u.viewport.zw;\n"
    "    out.position = float4(float3(p.x * 2 - 1, 1 - p.y * 2, v.a0.z) * w, w);\n"
    "    out.fog = v.a3.w;\n"
    "    return out;\n"
    "  }\n"
    "  out.position = u.wvp * float4(position, 1);\n"
    "  out.position.x -= u.half_pixel.x * out.position.w; out.position.y += u.half_pixel.y * out.position.w;\n"
    "  if (u.fog) {\n"
    "    float far = abs(eye.z), f = u.fog == 1 ? exp(-u.fog_range.z * far) : u.fog == 2 ? exp(-pow(u.fog_range.z * far, 2))\n"
    "                              : (u.fog_range.y - far) / (u.fog_range.y - u.fog_range.x);\n"
    "    out.fog = saturate(f);\n"
    "  }\n"
    "  if (!u.lighting) return out;\n"
    "  float3 at = (u.world * float4(position, 1)).xyz, n = (u.world * float4(normal, 0)).xyz;\n"
    "  n = dot(n, n) > 0 ? normalize(n) : n;\n"
    "  float4 diffuse = source(u.diffuse_from, u.diffuse, v.a2, v.a3), ambient = source(u.ambient_from, u.ambient, v.a2, v.a3);\n"
    "  float3 c = source(u.emissive_from, u.emissive, v.a2, v.a3).rgb + ambient.rgb * u.global.rgb, shine = 0;\n"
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
    "    if (u.highlight && dot(n, to) > 0) {\n"
    "      float3 half_way = normalize(to + normalize(u.camera.xyz - at));\n"
    "      shine += strength * u.specular.rgb * l.specular.rgb * pow(max(dot(n, half_way), 0.0), u.power);\n"
    "    }\n"
    "  }\n"
    "  out.color0 = float4(saturate(c), diffuse.a); out.color1 = float4(saturate(shine), 0);\n"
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
    for (; n < 8 && d->s.stage[n][1] != 1; n++) {
        if (!reads_texture(d->s.stage[n])) continue;
        if (d->s.textures[n]) *textured |= 1u << n;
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
// Direct3D switches off what would combine a texture that is not there: what
// came so far stays.
static bool switched_off(uint32_t op, uint32_t a, uint32_t b, bool textured) {
    return !textured && ((op != 3 && (a & 15) == 2) || (op != 2 && (b & 15) == 2));
}
static NSString *fixed_fragment(struct device *d, int stages, uint32_t textured, uint32_t shapes) {
    NSMutableString *out = [NSMutableString stringWithString:@"#include <metal_stdlib>\nusing namespace metal;\n" VARYINGS FINISH
        "fragment float4 shade(F in [[stage_in]], constant float4 *after [[buffer(11)]], constant float4 &tfactor [[buffer(12)]]"];
    for (int i = 0; i < 8; i++) {
        int shape = shapes >> 2 * i & 3;
        if (textured >> i & 1) [out appendFormat:@", %s<float> tex%d [[texture(%d)]], sampler smp%d [[sampler(%d)]]",
            shape == CUBE ? "texturecube" : shape == VOLUME ? "texture3d" : "texture2d", i, i, i, i];
    }
    [out appendString:@") {\n  float4 current = in.color0, temp = 0;\n"];
    for (int i = 0; i < stages; i++) {
        const uint32_t *t = d->s.stage[i];
        bool has = textured >> i & 1;
        [out appendString:@"  {\n"];
        if (has) {
            int shape = shapes >> 2 * i & 3, count = t[24] & 7;
            NSString *at = [NSString stringWithFormat:@"in.t%d.%s", i, shape ? "xyz" : "xy"];
            // Projected: by the last of the coordinates there are.
            if (t[24] & 256) at = [NSString stringWithFormat:@"(%@ / in.t%d.%c)", at, i, "xyzw"[count >= 2 ? count - 1 : 3]];
            [out appendFormat:@"    float4 texel = tex%d.sample(smp%d, %@);\n", i, i, at];
        } else {
            [out appendString:@"    float4 texel = current;\n"];
        }
        NSString *color = switched_off(t[1], t[2], t[3], has) ? @"current"
            : operation(t[1], argument(t[2], has), argument(t[3], has), argument(t[26], has));
        // An alpha that is turned off keeps what was there.
        NSString *alpha = t[4] == 1 || switched_off(t[4], t[5], t[6], has) ? @"current" : operation(t[4], argument(t[5], has), argument(t[6], has), argument(t[27], has));
        [out appendFormat:@"    %@ = float4((%@).rgb, (%@).a);\n  }\n", t[28] == 5 ? @"temp" : @"current", color, alpha];
    }
    if (d->s.states[29]) [out appendString:@"  current.rgb = saturate(current.rgb + in.color1.rgb);\n"];
    [out appendString:@"  return finish(current, in, after);\n}\n"];
    return out;
}

static void set_lighting(struct device *d, id<MTLRenderCommandEncoder> e, struct fixed_uniforms *u, const struct layout *l) {
    static struct fixed_light lights[8];
    int n = 0;
    for (int i = 0; i < 32 && n < 8; i++) {
        if (!d->s.lit[i]) continue;
        const struct light *s = &d->s.lights[i];
        struct fixed_light *to = &lights[n++];
        memcpy(to->diffuse, s->diffuse, 16), memcpy(to->specular, s->specular, 16), memcpy(to->ambient, s->ambient, 16);
        memcpy(to->position, s->position, 12), to->position[3] = s->type;
        memcpy(to->direction, s->direction, 12), to->direction[3] = s->range;
        memcpy(to->attenuation, s->attenuation, 12), to->attenuation[3] = s->falloff;
        to->cone[0] = cosf(s->theta / 2), to->cone[1] = cosf(s->phi / 2);
    }
    u->lights = n;
    u->lighting = d->s.states[137] != 0;
    memcpy(u->diffuse, d->s.material, 16), memcpy(u->ambient, d->s.material + 4, 16), memcpy(u->specular, d->s.material + 8, 16);
    memcpy(u->emissive, d->s.material + 12, 16);
    u->power = d->s.material[16], u->highlight = d->s.states[29] != 0;
    uint32_t a = d->s.states[139];
    u->global[0] = (a >> 16 & 255) / 255.f, u->global[1] = (a >> 8 & 255) / 255.f, u->global[2] = (a & 255) / 255.f;
    // A colour comes from the vertex only if the vertex has it.
#define FROM(state) (d->s.states[141] && ((d->s.states[state] == 1 && l->at[2].format) || (d->s.states[state] == 2 && l->at[3].format)) ? d->s.states[state] : 0)
    u->diffuse_from = FROM(145), u->ambient_from = FROM(147), u->emissive_from = FROM(148);
    const float *v = d->s.view.m;
    for (int i = 0; i < 3; i++) u->camera[i] = -(v[12] * v[4 * i] + v[13] * v[4 * i + 1] + v[14] * v[4 * i + 2]);
    [e setVertexBytes:lights length:sizeof lights atIndex:20];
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
        MTLBlendFactorSourceAlphaSaturated, MTLBlendFactorSourceAlpha, MTLBlendFactorOneMinusSourceAlpha, MTLBlendFactorBlendColor,
        MTLBlendFactorOneMinusBlendColor};
    return f < 16 ? all[f] : MTLBlendFactorOne;
}
static MTLBlendOperation blend_operation(uint32_t op) {
    static const MTLBlendOperation all[] = {MTLBlendOperationAdd, MTLBlendOperationSubtract, MTLBlendOperationReverseSubtract,
        MTLBlendOperationMin, MTLBlendOperationMax};
    return op >= 1 && op <= 5 ? all[op - 1] : MTLBlendOperationAdd;
}
static float number(uint32_t v) {
    float f;
    memcpy(&f, &v, 4);
    return f;
}
static MTLStencilDescriptor *stencil_of(const uint32_t *s, uint32_t fail, uint32_t depth_fail, uint32_t pass, uint32_t compare) {
    MTLStencilDescriptor *d = [[MTLStencilDescriptor new] autorelease];
#define OP(v) (MTLStencilOperation)((v) >= 1 && (v) <= 8 ? (v) - 1 : 0)
    d.stencilFailureOperation = OP(s[fail]), d.depthFailureOperation = OP(s[depth_fail]), d.depthStencilPassOperation = OP(s[pass]);
    d.stencilCompareFunction = s[compare] >= 1 && s[compare] <= 8 ? (MTLCompareFunction)(s[compare] - 1) : MTLCompareFunctionAlways;
    d.readMask = s[58], d.writeMask = s[59];
    return d;
}

static id<MTLSamplerState> sampler_of(struct device *d, int n) {
    const uint32_t *s = d->s.sampler[n];
    NSString *key = [NSString stringWithFormat:@"%u %u %u %u %u %u %u %u %u", s[1], s[2], s[3], s[4], s[5], s[6], s[7], s[9], s[10]];
    id<MTLSamplerState> sampler = d->samplers[key];
    if (sampler) return sampler;
    MTLSamplerDescriptor *desc = [[MTLSamplerDescriptor new] autorelease];
    static const MTLSamplerAddressMode modes[] = {MTLSamplerAddressModeRepeat, MTLSamplerAddressModeRepeat,
        MTLSamplerAddressModeMirrorRepeat, MTLSamplerAddressModeClampToEdge, MTLSamplerAddressModeClampToBorderColor,
        MTLSamplerAddressModeMirrorClampToEdge};
    desc.sAddressMode = modes[s[1] < 6 ? s[1] : 0], desc.tAddressMode = modes[s[2] < 6 ? s[2] : 0], desc.rAddressMode = modes[s[3] < 6 ? s[3] : 0];
    // Of the colours of a border there are these three.
    desc.borderColor = s[4] >> 24 < 128 ? MTLSamplerBorderColorTransparentBlack
        : (s[4] & 0xffffff) ? MTLSamplerBorderColorOpaqueWhite : MTLSamplerBorderColorOpaqueBlack;
    desc.magFilter = s[5] >= 2 ? MTLSamplerMinMagFilterLinear : MTLSamplerMinMagFilterNearest;
    desc.minFilter = s[6] >= 2 ? MTLSamplerMinMagFilterLinear : MTLSamplerMinMagFilterNearest;
    desc.mipFilter = s[7] == 0 ? MTLSamplerMipFilterNotMipmapped : s[7] >= 2 ? MTLSamplerMipFilterLinear : MTLSamplerMipFilterNearest;
    desc.lodMinClamp = s[9];
    if (s[6] == 3) desc.maxAnisotropy = s[10] < 1 ? 1 : s[10] > 16 ? 16 : s[10];
    d->samplers[key] = sampler = [[d->gpu newSamplerStateWithDescriptor:desc] autorelease];
    return sampler;
}

// Set everything a draw needs but its vertices. False if it cannot be drawn.
static bool prepare(struct device *d, const uint32_t *strides) {
    const uint32_t *states = d->s.states;
    struct layout l = {0};
    if (d->s.declaration) layout_of_declaration(d->s.declaration, &l);
    else if (d->s.fvf) layout_of_fvf(d->s.fvf, &l);
    else return false;
    if (!d->color[0]) return false;
    struct shader *vs = l.transformed ? NULL : d->s.vs, *ps = d->s.ps;
    uint32_t textured = 0, shapes = 0;
    int stages = ps ? 0 : stages_of(d, &textured);
    for (int i = 0; i < 16; i++)
        if (d->s.textures[i]) shapes |= (uint32_t)d->s.textures[i]->shape << 2 * i;
    uint32_t reads = vs ? vs->inputs : 0x3fff;

    id<MTLFunction> vertex = vs ? vs->function : fixed_function(d, fixed_vertex());
    uint32_t read_shapes = 0;
    for (int i = 0; i < 16; i++)
        if (ps && ps->samplers >> i & 1) read_shapes |= shapes & 3u << 2 * i;
    id<MTLFunction> fragment = ps ? function_of(d, ps, read_shapes) : fixed_function(d, fixed_fragment(d, stages, textured, shapes));
    if (!vertex || !fragment) return false;

    MTLVertexDescriptor *v = [MTLVertexDescriptor vertexDescriptor];
    NSMutableString *key = [NSMutableString stringWithFormat:@"%p %p", vertex, fragment];
    bool filled = false;
    uint32_t instanced = d->streams[0].frequency & 0x40000000;
    for (int i = 0; i <= 16; i++) {
        d->scale[i] = 1;
        if (!(reads >> i & 1)) continue;
        struct slot s = l.at[i];
        // The fixed stages take matrix numbers in the order of their bytes,
        // however the vertex format names them.
        if (!vs && i == 13 && s.format == MTLVertexFormatUChar4Normalized_BGRA) s.format = MTLVertexFormatUChar4Normalized, s.scale = 255;
        if (s.format) {
            d->scale[i] = s.scale;
            v.attributes[i].format = s.format, v.attributes[i].offset = s.offset, v.attributes[i].bufferIndex = s.stream;
            if (strides[s.stream] % 4 || s.offset % 4 || !strides[s.stream]) {
                ONCE("vertices of %u bytes with an attribute at %u are not implemented\n", strides[s.stream], s.offset);
                return false;
            }
            v.layouts[s.stream].stride = strides[s.stream];
            uint32_t frequency = d->streams[s.stream].frequency;
            if (instanced && frequency & 0x80000000) {
                v.layouts[s.stream].stepFunction = MTLVertexStepFunctionPerInstance;
                v.layouts[s.stream].stepRate = frequency & 0x3fffffff ?: 1;
            }
            [key appendFormat:@" %d:%d,%d,%lu,%u,%u", i, s.stream, s.offset, (unsigned long)s.format, strides[s.stream], instanced ? frequency : 0];
        } else {
            // What the vertices do not have: white for the colour, else nought.
            v.attributes[i].format = MTLVertexFormatFloat4, v.attributes[i].offset = i == 2 ? 0 : 16, v.attributes[i].bufferIndex = 16;
            filled = true;
            [key appendFormat:@" %d-", i];
        }
    }
    if (filled) v.layouts[16].stride = 32, v.layouts[16].stepFunction = MTLVertexStepFunctionConstant, v.layouts[16].stepRate = 0;
    bool blend = states[27], apart = states[206];
    uint32_t from = states[19], to = states[20], op = states[171] ?: 1;
    uint32_t alpha_from = apart ? states[207] : from, alpha_to = apart ? states[208] : to, alpha_op = apart ? states[209] : op;
    // These two set both factors.
    if (from == 12) from = 5, to = 6;
    else if (from == 13) from = 6, to = 5;
    const uint32_t masks[4] = {states[168], states[190], states[191], states[192]};
    [key appendFormat:@" %u,%u,%u,%u,%u,%u,%u", blend, from, to, op, alpha_from, alpha_to, alpha_op];
    for (int i = 0; i < 4; i++)
        if (d->color[i]) [key appendFormat:@" %lu:%u", (unsigned long)target_of(d, d->color[i]).pixelFormat, masks[i]];
    bool has_depth = depth_of(d) != NULL;
    [key appendFormat:@" %d", has_depth];
    id<MTLRenderPipelineState> pipeline = d->pipelines[key];
    if (!pipeline) {
        MTLRenderPipelineDescriptor *p = [[MTLRenderPipelineDescriptor new] autorelease];
        p.vertexFunction = vertex, p.fragmentFunction = fragment, p.vertexDescriptor = v;
        for (int i = 0; i < 4; i++) {
            if (!d->color[i]) continue;
            MTLRenderPipelineColorAttachmentDescriptor *c = p.colorAttachments[i];
            c.pixelFormat = target_of(d, d->color[i]).pixelFormat;
            uint32_t mask = masks[i];
            c.writeMask = (mask & 1 ? MTLColorWriteMaskRed : 0) | (mask & 2 ? MTLColorWriteMaskGreen : 0)
                | (mask & 4 ? MTLColorWriteMaskBlue : 0) | (mask & 8 ? MTLColorWriteMaskAlpha : 0);
            // Numbers of 32 bits cannot be blended.
            if (blend && c.pixelFormat != MTLPixelFormatRGBA32Float) {
                c.blendingEnabled = YES;
                c.sourceRGBBlendFactor = factor(from), c.destinationRGBBlendFactor = factor(to), c.rgbBlendOperation = blend_operation(op);
                c.sourceAlphaBlendFactor = factor(alpha_from), c.destinationAlphaBlendFactor = factor(alpha_to);
                c.alphaBlendOperation = blend_operation(alpha_op);
            }
        }
        if (has_depth) p.depthAttachmentPixelFormat = p.stencilAttachmentPixelFormat = MTLPixelFormatDepth32Float_Stencil8;
        NSError *error = nil;
        pipeline = [[d->gpu newRenderPipelineStateWithDescriptor:p error:&error] autorelease];
        if (!pipeline) {
            ONCE("Metal does not accept a pipeline: %s\n", error.localizedDescription.UTF8String);
            return false;
        }
        d->pipelines[key] = pipeline;
    }

    // Textures are brought up to date before the pass that reads them.
    uint32_t samplers = ps ? ps->samplers : textured;
    id<MTLTexture> textures[16] = {0};
    for (int i = 0; i < 16; i++)
        if (samplers >> i & 1 && d->s.textures[i]) textures[i] = upload(d, d->s.textures[i]);

    id<MTLRenderCommandEncoder> e = pass(d);
    [e setRenderPipelineState:pipeline];
    if (filled) {
        static const float defaults[8] = {1, 1, 1, 1, 0, 0, 0, 0};
        [e setVertexBytes:defaults length:sizeof defaults atIndex:16];
    }

    if (has_depth) {
        bool depth = states[7], write = depth && states[14];
        uint32_t compare = depth ? states[23] : 8;
        bool stencil = states[52], two = states[185];
        NSString *dk = [NSString stringWithFormat:@"%u %d", compare, write];
        if (stencil)
            dk = [dk stringByAppendingFormat:@" %u,%u,%u,%u,%x,%x %d,%u,%u,%u,%u", states[53], states[54], states[55], states[56], states[58],
                  states[59], two, states[186], states[187], states[188], states[189]];
        id<MTLDepthStencilState> ds = d->depths[dk];
        if (!ds) {
            MTLDepthStencilDescriptor *desc = [[MTLDepthStencilDescriptor new] autorelease];
            desc.depthCompareFunction = compare >= 1 && compare <= 8 ? (MTLCompareFunction)(compare - 1) : MTLCompareFunctionAlways;
            desc.depthWriteEnabled = write;
            if (stencil) {
                desc.frontFaceStencil = stencil_of(states, 53, 54, 55, 56);
                desc.backFaceStencil = two ? stencil_of(states, 186, 187, 188, 189) : desc.frontFaceStencil;
            }
            d->depths[dk] = ds = [[d->gpu newDepthStencilStateWithDescriptor:desc] autorelease];
        }
        [e setDepthStencilState:ds];
        [e setStencilReferenceValue:states[57]];
    }
    [e setFrontFacingWinding:MTLWindingClockwise];
    [e setCullMode:states[22] == 3 ? MTLCullModeBack : states[22] == 2 ? MTLCullModeFront : MTLCullModeNone];
    [e setTriangleFillMode:states[8] == 2 ? MTLTriangleFillModeLines : MTLTriangleFillModeFill];
    // In steps of the depth, not of a fraction of it.
    [e setDepthBias:number(states[195]) * (1 << 24) slopeScale:number(states[175]) clamp:0];
    float constant[4];
    argb(states[193], constant);
    [e setBlendColorRed:constant[0] green:constant[1] blue:constant[2] alpha:constant[3]];
    [e setViewport:(MTLViewport){d->s.viewport.x, d->s.viewport.y, d->s.viewport.width, d->s.viewport.height, d->s.viewport.near, d->s.viewport.far}];
    rect r = area_of(d);
    if (states[174]) {
        if (d->s.scissor.left > r.left) r.left = d->s.scissor.left;
        if (d->s.scissor.top > r.top) r.top = d->s.scissor.top;
        if (d->s.scissor.right < r.right) r.right = d->s.scissor.right;
        if (d->s.scissor.bottom < r.bottom) r.bottom = d->s.scissor.bottom;
        if (r.right <= r.left || r.bottom <= r.top) return false;
    }
    [e setScissorRect:(MTLScissorRect){r.left, r.top, r.right - r.left, r.bottom - r.top}];

    float half[2] = {1.0f / (d->s.viewport.width ?: 1), 1.0f / (d->s.viewport.height ?: 1)};
    [e setVertexBytes:d->scale length:sizeof d->scale atIndex:21];
    // The kind of fog: of the table by the depth, or as the vertices give it.
    int table = states[28] ? states[35] : 0, fog = !states[28] ? 0 : table ? table : 4;
    if (vs) {
        [e setVertexBytes:d->s.vs_constants length:sizeof d->s.vs_constants atIndex:17];
        [e setVertexBytes:half length:sizeof half atIndex:18];
        [e setVertexBytes:d->s.vs_integers length:sizeof d->s.vs_integers atIndex:22];
        [e setVertexBytes:d->s.vs_booleans length:sizeof d->s.vs_booleans atIndex:23];
    } else {
        struct fixed_uniforms u = {0};
        // D3DRS_VERTEXBLEND: that many weights and one matrix more, or 256 for
        // one matrix with no weight.
        uint32_t blend = states[151];
        int matrices = blend >= 1 && blend <= 3 ? blend + 1 : blend == 256 ? 1 : 0;
        if (blend == 255) ONCE("tweening between two positions is not implemented\n");
        if (matrices && !l.transformed) u.blend = matrices | (states[167] ? 0x100 : 0);
        matrix one;
        identity(&one);
        const matrix *world = u.blend ? &one : &d->s.world;
        u.wv = times(world, &d->s.view);
        u.wvp = times(&u.wv, &d->s.projection);
        u.world = *world;
        matrix worlds[4] = {d->s.world, d->s.blended[0], d->s.blended[1], d->s.blended[2]};
        if (u.blend & 0x100) {
            // More than can be given as bytes.
            id<MTLBuffer> all = [d->gpu newBufferWithLength:256 * sizeof(matrix) options:MTLResourceStorageModeShared];
            memcpy(all.contents, &d->s.world, sizeof(matrix));
            memcpy((matrix *)all.contents + 1, d->s.blended, sizeof d->s.blended);
            [e setVertexBuffer:all offset:0 atIndex:24];
            [all release];
        } else
            [e setVertexBytes:worlds length:sizeof worlds atIndex:24];
        memcpy(u.texture, d->s.texture_matrix, sizeof u.texture);
        u.viewport[0] = d->s.viewport.x, u.viewport[1] = d->s.viewport.y, u.viewport[2] = d->s.viewport.width, u.viewport[3] = d->s.viewport.height;
        u.half[0] = half[0], u.half[1] = half[1], u.transformed = l.transformed;
        for (int i = 0; i < 8; i++) {
            const uint32_t *t = d->s.stage[i];
            int which = t[11] & 7;
            MTLVertexFormat f = l.at[4 + which].format;
            u.coordinates[i][0] = which, u.coordinates[i][1] = t[11] >> 16, u.coordinates[i][2] = t[24] & 7;
            u.coordinates[i][3] = f == MTLVertexFormatFloat ? 1 : f == MTLVertexFormatFloat2 ? 2 : f == MTLVertexFormatFloat3 ? 3 : 4;
        }
        if (states[28] && !states[35] && !l.transformed) u.fog = states[140];
        u.fog_range[0] = number(states[36]), u.fog_range[1] = number(states[37]), u.fog_range[2] = number(states[38]);
        set_lighting(d, e, &u, &l);
        [e setVertexBytes:&u length:sizeof u atIndex:19];
    }
    // Fog by distance needs a projection that keeps it in w.
    float after[12] = {states[24] & 255, states[15] ? states[25] : 8, fog, d->s.projection.m[11] != 0};
    argb(states[34], after + 4);
    after[8] = number(states[36]), after[9] = number(states[37]), after[10] = number(states[38]);
    [e setFragmentBytes:after length:sizeof after atIndex:11];
    if (ps) {
        float bump[16][4] = {0};
        for (int i = 0; i < 8; i++) {
            for (int k = 0; k < 4; k++) bump[2 * i][k] = number(d->s.stage[i][7 + k]);
            bump[2 * i + 1][0] = number(d->s.stage[i][22]), bump[2 * i + 1][1] = number(d->s.stage[i][23]);
        }
        [e setFragmentBytes:d->s.ps_constants length:sizeof d->s.ps_constants atIndex:10];
        [e setFragmentBytes:d->s.ps_integers length:sizeof d->s.ps_integers atIndex:13];
        [e setFragmentBytes:d->s.ps_booleans length:sizeof d->s.ps_booleans atIndex:14];
        [e setFragmentBytes:bump length:sizeof bump atIndex:15];
    } else {
        float tfactor[4];
        argb(states[60], tfactor);
        [e setFragmentBytes:tfactor length:sizeof tfactor atIndex:12];
    }
    for (int i = 0; i < 16; i++) {
        if (!(samplers >> i & 1)) continue;
        [e setFragmentTexture:textures[i] atIndex:i];
        [e setFragmentSamplerState:sampler_of(d, i) atIndex:i];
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
    uint32_t instances = d->streams[0].frequency & 0x40000000 ? d->streams[0].frequency & 0x3fffffff ?: 1 : 1;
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
                   instanceCount:instances baseVertex:base baseInstance:0];
    } else if (indices) {
        if (!index_buffer)
            index_buffer = [[d->gpu newBufferWithBytes:indices length:count * size options:MTLResourceStorageModeShared] autorelease];
        [e drawIndexedPrimitives:types[type] indexCount:count indexType:size == 2 ? MTLIndexTypeUInt16 : MTLIndexTypeUInt32
                     indexBuffer:index_buffer indexBufferOffset:index_offset instanceCount:instances baseVertex:base baseInstance:0];
    } else {
        [e drawPrimitives:types[type] vertexStart:first vertexCount:count instanceCount:instances];
    }
}

static int draw_streams(struct device *d, uint32_t type, uint32_t primitives, uint32_t first, bool indexed, uint32_t start, int base) {
    if (type < 1 || type > 6 || !primitives) return INVALIDCALL;
    if (indexed && !d->s.indices) return INVALIDCALL;
    @autoreleasepool {
        uint32_t strides[16];
        for (int i = 0; i < 16; i++) strides[i] = d->streams[i].stride;
        if (!prepare(d, strides)) return 0;
        for (int i = 0; i < 16; i++)
            if (d->s.buffers[i])
                [d->pass setVertexBuffer:copy_of(d, d->s.buffers[i]) offset:d->streams[i].offset atIndex:i];
        if (!indexed) {
            draw(d, type, primitives, first, NULL, 0, nil, 0, 0);
        } else {
            struct buffer *b = d->s.indices;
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
        uint32_t strides[16] = {stride};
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
    HOLD(d->s.buffers[0], NULL);
    return result;
}
int w_IDirect3DDevice9_DrawIndexedPrimitiveUP(struct device *d, uint32_t type, uint32_t min, uint32_t count, uint32_t primitives,
                                             const void *indices, uint32_t format, const void *vertices, uint32_t stride) {
    int result = draw_memory(d, type, primitives, vertices, stride, min + count, indices, format == INDEX16 ? 2 : 4);
    HOLD(d->s.buffers[0], NULL);
    HOLD(d->s.indices, NULL);
    return result;
}

// ---- What is seldom asked for -----------------------------------------------

// There is no other renderer to register, and no surfaces of patches, which the
// capabilities do not offer.
int w_IDirect3D9_RegisterSoftwareDevice(struct object *f, void *initialize) { return NOTAVAILABLE; }
int w_IDirect3DDevice9_DrawRectPatch(struct device *d, uint32_t n, const float *segments, const void *info) { return INVALIDCALL; }
int w_IDirect3DDevice9_DrawTriPatch(struct device *d, uint32_t n, const float *segments, const void *info) { return INVALIDCALL; }
int w_IDirect3DDevice9_DeletePatch(struct device *d, uint32_t n) { return INVALIDCALL; }

// Vertices of the fixed stages, transformed here into a buffer of vertices that
// are drawn as they are. Lit colors and vertex shaders are not worked out.
int w_IDirect3DDevice9_ProcessVertices(struct device *d, uint32_t first, uint32_t at, uint32_t count, struct buffer *to,
                                       struct declaration *as, uint32_t flags) {
    struct buffer *from = d->s.buffers[0];
    uint32_t fvf = d->s.fvf, out = to ? to->fvf : 0, stride = d->streams[0].stride;
    if (!from || !to || d->s.vs || (out & 0x400e) != 4 || (fvf & 0x400e) != 2 || !stride) return INVALIDCALL;
    struct layout in = {0}, made = {0};
    layout_of_fvf(fvf, &in), layout_of_fvf(out, &made);
    uint32_t size = 16 + (out & 0x10 ? 12 : 0) + (out & 0x20 ? 4 : 0) + (out & 0x40 ? 4 : 0) + (out & 0x80 ? 4 : 0);
    for (uint32_t i = 0; i < (out >> 8 & 15); i++) size += (const int[]){8, 12, 16, 4}[out >> (16 + 2 * i) & 3];
    if ((uint64_t)d->streams[0].offset + (uint64_t)(first + count) * stride > from->length || (uint64_t)(at + count) * size > to->length)
        return INVALIDCALL;
    matrix wv = times(&d->s.world, &d->s.view), wvp = times(&wv, &d->s.projection);
    const uint8_t *source = from->bytes + d->streams[0].offset + (size_t)first * stride;
    uint8_t *target = to->bytes + (size_t)at * size;
    for (uint32_t n = 0; n < count; n++, source += stride, target += size) {
        const float *p = (const float *)source, *m = wvp.m;
        float v[4];
        for (int i = 0; i < 4; i++) v[i] = p[0] * m[i] + p[1] * m[4 + i] + p[2] * m[8 + i] + m[12 + i];
        float r = v[3] != 0 ? 1 / v[3] : 1;
        float position[4] = {d->s.viewport.x + (v[0] * r + 1) * d->s.viewport.width / 2,
                             d->s.viewport.y + (1 - v[1] * r) * d->s.viewport.height / 2,
                             d->s.viewport.near + v[2] * r * (d->s.viewport.far - d->s.viewport.near), r};
        memcpy(target, position, 16);
        if (flags & 1) continue;   // the rest is not to be copied
        // The two colors and the texture coordinates, where both have them.
        for (int k = 2; k < 12; k++) {
            if (!made.at[k].format) continue;
            int length = k < 4 ? 4 : (const int[]){8, 12, 16, 4}[out >> (16 + 2 * (k - 4)) & 3];
            if (in.at[k].format) memcpy(target + made.at[k].offset, source + in.at[k].offset, length);
            else if (k == 2) memset(target + made.at[k].offset, 255, 4);
            else memset(target + made.at[k].offset, 0, length);
        }
    }
    to->changed = true;
    return 0;
}

// A level of a volume texture by itself.
static void release_texture_of(struct object *o) { w_d3d9_Release(&((struct volume *)o)->texture->o); }
int w_IDirect3DVolumeTexture9_GetVolumeLevel(struct texture *t, uint32_t level, struct volume **to) {
    static void **table;
    static const char *const names[] = {"QueryInterface", "AddRef", "Release", "GetDevice", "SetPrivateData", "GetPrivateData",
        "FreePrivateData", "GetContainer", "GetDesc", "LockBox", "UnlockBox"};
    if (level >= t->levels) return INVALIDCALL;
    if (!table) table = table_of("IDirect3DVolume9", names, 11);
    struct volume *v = object_new(sizeof *v, VOLUME_LEVEL, table);
    v->texture = t, v->level = level, t->o.refs++;
    give(to, v);
    v->o.refs--;
    return 0;
}
int w_IDirect3DVolume9_GetContainer(struct volume *v, const void *iid, struct object **to) {
    give(to, v->texture);
    return 0;
}
int w_IDirect3DVolume9_GetDesc(struct volume *v, uint32_t *to) { return w_IDirect3DVolumeTexture9_GetLevelDesc(v->texture, v->level, to); }
int w_IDirect3DVolume9_LockBox(struct volume *v, struct locked_box *to, const uint32_t *part, uint32_t flags) {
    return w_IDirect3DVolumeTexture9_LockBox(v->texture, v->level, to, part, flags);
}
int w_IDirect3DVolume9_UnlockBox(struct volume *v) { return w_IDirect3DVolumeTexture9_UnlockBox(v->texture, v->level); }
ANY_RESOURCE(IDirect3DVolume9)

#ifdef BL32
// A surface as GDI draws to it: a bitmap with its pixels, which go back when
// the device context is given up. One of a surface at a time.
extern uint64_t w_CreateCompatibleDC(uint64_t), w_CreateDIBSection(uint64_t, const void *, uint32_t, void **, uint64_t, uint32_t);
extern uint64_t w_SelectObject(uint64_t, uint64_t);
extern int w_DeleteDC(uint64_t), w_DeleteObject(uint64_t);
static struct held { struct surface *surface; uint64_t dc, bitmap, was; uint8_t *pixels; } held_dcs[16];
int w_IDirect3DSurface9_GetDC(struct surface *s, uint32_t *to) {
    int bits = s->format == 21 || s->format == 22 ? 32 : s->format == 20 ? 24 : s->format == 23 || s->format == 25 || s->format == 24 ? 16 : 0;
    struct held *h = NULL;
    for (int i = 0; i < 16; i++) {
        if (held_dcs[i].surface == s) return INVALIDCALL;
        if (!h && !held_dcs[i].surface) h = &held_dcs[i];
    }
    uint8_t *bytes = s->texture ? s->texture->bytes[slot_of(s->face, s->level)] : s->bytes;
    if (!bits || !h || !bytes) return INVALIDCALL;
    struct { uint32_t size; int32_t width, height; uint16_t planes, bits; uint32_t compression, more[5], masks[3]; }
        info = {40, s->width, -s->height, 1, bits};
    if (bits == 16) {
        info.compression = 3;
        info.masks[0] = s->format == 23 ? 0xf800 : 0x7c00, info.masks[1] = s->format == 23 ? 0x07e0 : 0x03e0, info.masks[2] = 0x1f;
    }
    void *pixels = NULL;
    uint64_t dc = w_CreateCompatibleDC(0), bitmap = w_CreateDIBSection(dc, &info, 0, &pixels, 0, 0);
    if (!bitmap || !pixels) {
        w_DeleteDC(dc);
        return INVALIDCALL;
    }
    int pitch = pitch_of(s->format, s->width), row = (s->width * bits + 31) / 32 * 4;
    for (int y = 0; y < s->height; y++) memcpy((uint8_t *)pixels + y * row, bytes + y * pitch, s->width * bits / 8);
    *h = (struct held){s, dc, bitmap, w_SelectObject(dc, bitmap), pixels};
    *to = (uint32_t)dc;
    return 0;
}
int w_IDirect3DSurface9_ReleaseDC(struct surface *s, uint32_t dc) {
    for (int i = 0; i < 16; i++) {
        struct held *h = &held_dcs[i];
        if (h->surface != s || (uint32_t)h->dc != dc) continue;
        int bits = s->format == 21 || s->format == 22 ? 32 : s->format == 20 ? 24 : 16;
        int pitch = pitch_of(s->format, s->width), row = (s->width * bits + 31) / 32 * 4;
        uint8_t *bytes = s->texture ? s->texture->bytes[slot_of(s->face, s->level)] : s->bytes;
        for (int y = 0; y < s->height; y++) memcpy(bytes + y * pitch, h->pixels + y * row, s->width * bits / 8);
        if (s->texture) s->texture->changed = true;
        w_SelectObject(h->dc, h->was);
        w_DeleteObject(h->bitmap);
        w_DeleteDC(h->dc);
        h->surface = NULL;
        return 0;
    }
    return INVALIDCALL;
}
#endif

// ---- Not written ------------------------------------------------------------

#define MISSING(name) int w_##name(void *o, ...) { return missing(#name); }
#ifndef BL32
MISSING(IDirect3DSurface9_GetDC)
MISSING(IDirect3DSurface9_ReleaseDC)
#endif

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
