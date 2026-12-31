//! COM objects as the program sees them: in its memory, beginning with a table
//! of functions in the order of the interface.

use crate::core::{self, global, *};
use std::collections::BTreeMap;

/// The interfaces and their methods after `QueryInterface`, `AddRef` and
/// `Release`.
pub const INTERFACES: [(&str, &str); 39] = [
    ("IGameExplorer", "AddGame RemoveGame UpdateGame VerifyAccess"),
    ("IWMSyncReader", "Open Close SetRange SetRangeByFrame GetNextSample SetStreamsSelected GetStreamSelected \
        SetReadStreamSamples GetReadStreamSamples GetOutputSetting SetOutputSetting GetOutputCount GetOutputProps \
        SetOutputProps GetOutputFormatCount GetOutputFormat GetOutputNumberForStream GetStreamNumberForOutput \
        GetMaxOutputSampleSize GetMaxStreamSampleSize OpenStream"),
    ("IWMOutputMediaProps", "GetType GetMediaType SetMediaType GetStreamGroupName GetConnectionName"),
    ("IWMHeaderInfo", "GetAttributeCount GetAttributeByIndex GetAttributeByName SetAttribute GetMarkerCount GetMarker \
        AddMarker RemoveMarker GetScriptCount GetScript AddScript RemoveScript"),
    ("INSSBuffer", "GetLength SetLength GetMaxLength GetBuffer GetBufferAndLength"),
    ("IStream", "Read Write Seek SetSize CopyTo Commit Revert LockRegion UnlockRegion Stat Clone"),
    ("IDirectDraw7", "Compact CreateClipper CreatePalette CreateSurface DuplicateSurface EnumDisplayModes EnumSurfaces \
        FlipToGDISurface GetCaps GetDisplayMode GetFourCCCodes GetGDISurface GetMonitorFrequency GetScanLine \
        GetVerticalBlankStatus Initialize RestoreDisplayMode SetCooperativeLevel SetDisplayMode WaitForVerticalBlank \
        GetAvailableVidMem GetSurfaceFromDC RestoreAllSurfaces TestCooperativeLevel GetDeviceIdentifier StartModeTest \
        EvaluateMode"),
    ("IGraphBuilder", "AddFilter RemoveFilter EnumFilters FindFilterByName ConnectDirect Reconnect Disconnect \
        SetDefaultSyncSource Connect Render RenderFile AddSourceFilter SetLogFile Abort \
        ShouldOperationContinue"),
    ("IMediaControl", "GetTypeInfoCount GetTypeInfo GetIDsOfNames Invoke Run Pause Stop GetState RenderFile AddSourceFilter \
        get_FilterCollection get_RegFilterCollection StopWhenReady"),
    ("IMediaEventEx", "GetTypeInfoCount GetTypeInfo GetIDsOfNames Invoke GetEventHandle GetEvent WaitForCompletion \
        CancelDefaultHandling RestoreDefaultHandling FreeEventParams SetNotifyWindow SetNotifyFlags \
        GetNotifyFlags"),
    ("IVideoWindow", "GetTypeInfoCount GetTypeInfo GetIDsOfNames Invoke put_Caption get_Caption put_WindowStyle \
        get_WindowStyle put_WindowStyleEx get_WindowStyleEx put_AutoShow get_AutoShow put_WindowState \
        get_WindowState put_BackgroundPalette get_BackgroundPalette put_Visible get_Visible put_Left \
        get_Left put_Width get_Width put_Top get_Top put_Height get_Height put_Owner get_Owner \
        put_MessageDrain get_MessageDrain get_BorderColor put_BorderColor get_FullScreenMode \
        put_FullScreenMode SetWindowForeground NotifyOwnerMessage SetWindowPosition GetWindowPosition \
        GetMinIdealImageSize GetMaxIdealImageSize GetRestorePosition HideCursor IsCursorHidden"),
    ("IMediaSeeking", "GetCapabilities CheckCapabilities IsFormatSupported QueryPreferredFormat GetTimeFormat \
        IsUsingTimeFormat SetTimeFormat GetDuration GetStopPosition GetCurrentPosition ConvertTimeFormat \
        SetPositions GetPositions GetAvailable SetRate GetRate GetPreroll"),
    ("IDirectInputDevice8", "GetCapabilities EnumObjects GetProperty SetProperty Acquire Unacquire GetDeviceState GetDeviceData \
        SetDataFormat SetEventNotification SetCooperativeLevel GetObjectInfo GetDeviceInfo RunControlPanel \
        Initialize CreateEffect EnumEffects GetEffectInfo GetForceFeedbackState SendForceFeedbackCommand \
        EnumCreatedEffectObjects Escape Poll SendDeviceData EnumEffectsInFile WriteEffectToFile \
        BuildActionMap SetActionMap GetImageInfo"),
    ("IDirect3D8", "RegisterSoftwareDevice GetAdapterCount GetAdapterIdentifier GetAdapterModeCount EnumAdapterModes \
        GetAdapterDisplayMode CheckDeviceType CheckDeviceFormat CheckDeviceMultiSampleType CheckDepthStencilMatch \
        GetDeviceCaps GetAdapterMonitor CreateDevice"),
    ("IDirect3DDevice8", "TestCooperativeLevel GetAvailableTextureMem ResourceManagerDiscardBytes GetDirect3D GetDeviceCaps \
        GetDisplayMode GetCreationParameters SetCursorProperties SetCursorPosition ShowCursor CreateAdditionalSwapChain Reset \
        Present GetBackBuffer GetRasterStatus SetGammaRamp GetGammaRamp CreateTexture CreateVolumeTexture CreateCubeTexture \
        CreateVertexBuffer CreateIndexBuffer CreateRenderTarget CreateDepthStencilSurface CreateImageSurface CopyRects \
        UpdateTexture GetFrontBuffer SetRenderTarget GetRenderTarget GetDepthStencilSurface BeginScene EndScene Clear \
        SetTransform GetTransform MultiplyTransform SetViewport GetViewport SetMaterial GetMaterial SetLight GetLight \
        LightEnable GetLightEnable SetClipPlane GetClipPlane SetRenderState GetRenderState BeginStateBlock EndStateBlock \
        ApplyStateBlock CaptureStateBlock DeleteStateBlock CreateStateBlock SetClipStatus GetClipStatus GetTexture SetTexture \
        GetTextureStageState SetTextureStageState ValidateDevice GetInfo SetPaletteEntries GetPaletteEntries \
        SetCurrentTexturePalette GetCurrentTexturePalette DrawPrimitive DrawIndexedPrimitive DrawPrimitiveUP \
        DrawIndexedPrimitiveUP ProcessVertices CreateVertexShader SetVertexShader GetVertexShader DeleteVertexShader \
        SetVertexShaderConstant GetVertexShaderConstant GetVertexShaderDeclaration GetVertexShaderFunction SetStreamSource \
        GetStreamSource SetIndices GetIndices CreatePixelShader SetPixelShader GetPixelShader DeletePixelShader \
        SetPixelShaderConstant GetPixelShaderConstant GetPixelShaderFunction DrawRectPatch DrawTriPatch DeletePatch"),
    ("IDirect3DSurface8", "GetDevice SetPrivateData GetPrivateData FreePrivateData GetContainer GetDesc LockRect UnlockRect"),
    ("IDirect3DTexture8", "GetDevice SetPrivateData GetPrivateData FreePrivateData SetPriority GetPriority PreLoad GetType \
        SetLOD GetLOD GetLevelCount GetLevelDesc GetSurfaceLevel LockRect UnlockRect AddDirtyRect"),
    ("IDirect3DVertexBuffer8", "GetDevice SetPrivateData GetPrivateData FreePrivateData SetPriority GetPriority PreLoad GetType \
        Lock Unlock GetDesc"),
    ("IDirect3DIndexBuffer8", "GetDevice SetPrivateData GetPrivateData FreePrivateData SetPriority GetPriority PreLoad GetType \
        Lock Unlock GetDesc"),
    ("IDirectSound8", "CreateSoundBuffer GetCaps DuplicateSoundBuffer SetCooperativeLevel Compact GetSpeakerConfig \
        SetSpeakerConfig Initialize VerifyCertification"),
    ("IDirectSoundBuffer8", "GetCaps GetCurrentPosition GetFormat GetVolume GetPan GetFrequency GetStatus Initialize Lock Play \
        SetCurrentPosition SetFormat SetVolume SetPan SetFrequency Stop Unlock Restore SetFX AcquireResources GetObjectInPath"),
    ("IDirectSound3DBuffer", "GetAllParameters GetConeAngles GetConeOrientation GetConeOutsideVolume GetMaxDistance \
        GetMinDistance GetMode GetPosition GetVelocity SetAllParameters SetConeAngles SetConeOrientation SetConeOutsideVolume \
        SetMaxDistance SetMinDistance SetMode SetPosition SetVelocity"),
    ("IDirectSound3DListener", "GetAllParameters GetDistanceFactor GetDopplerFactor GetOrientation GetPosition GetRolloffFactor \
        GetVelocity SetAllParameters SetDistanceFactor SetDopplerFactor SetOrientation SetPosition SetRolloffFactor SetVelocity \
        CommitDeferredSettings"),
    ("IDirectInput8", "CreateDevice EnumDevices GetDeviceStatus RunControlPanel Initialize FindDevice EnumDevicesBySemantics \
        ConfigureDevices"),
    ("IDirect3D9", "RegisterSoftwareDevice GetAdapterCount GetAdapterIdentifier GetAdapterModeCount EnumAdapterModes \
        GetAdapterDisplayMode CheckDeviceType CheckDeviceFormat CheckDeviceMultiSampleType CheckDepthStencilMatch \
        CheckDeviceFormatConversion GetDeviceCaps GetAdapterMonitor CreateDevice"),
    ("IDirect3DDevice9", "TestCooperativeLevel GetAvailableTextureMem EvictManagedResources GetDirect3D GetDeviceCaps \
        GetDisplayMode GetCreationParameters SetCursorProperties SetCursorPosition ShowCursor CreateAdditionalSwapChain \
        GetSwapChain GetNumberOfSwapChains Reset Present GetBackBuffer GetRasterStatus SetDialogBoxMode SetGammaRamp \
        GetGammaRamp CreateTexture CreateVolumeTexture CreateCubeTexture CreateVertexBuffer CreateIndexBuffer \
        CreateRenderTarget CreateDepthStencilSurface UpdateSurface UpdateTexture GetRenderTargetData GetFrontBufferData \
        StretchRect ColorFill CreateOffscreenPlainSurface SetRenderTarget GetRenderTarget SetDepthStencilSurface \
        GetDepthStencilSurface BeginScene EndScene Clear SetTransform GetTransform MultiplyTransform SetViewport \
        GetViewport SetMaterial GetMaterial SetLight GetLight LightEnable GetLightEnable SetClipPlane GetClipPlane \
        SetRenderState GetRenderState CreateStateBlock BeginStateBlock EndStateBlock SetClipStatus GetClipStatus \
        GetTexture SetTexture GetTextureStageState SetTextureStageState GetSamplerState SetSamplerState ValidateDevice \
        SetPaletteEntries GetPaletteEntries SetCurrentTexturePalette GetCurrentTexturePalette SetScissorRect \
        GetScissorRect SetSoftwareVertexProcessing GetSoftwareVertexProcessing SetNPatchMode GetNPatchMode DrawPrimitive \
        DrawIndexedPrimitive DrawPrimitiveUP DrawIndexedPrimitiveUP ProcessVertices CreateVertexDeclaration \
        SetVertexDeclaration GetVertexDeclaration SetFVF GetFVF CreateVertexShader SetVertexShader GetVertexShader \
        SetVertexShaderConstantF GetVertexShaderConstantF SetVertexShaderConstantI GetVertexShaderConstantI \
        SetVertexShaderConstantB GetVertexShaderConstantB SetStreamSource GetStreamSource SetStreamSourceFreq \
        GetStreamSourceFreq SetIndices GetIndices CreatePixelShader SetPixelShader GetPixelShader SetPixelShaderConstantF \
        GetPixelShaderConstantF SetPixelShaderConstantI GetPixelShaderConstantI SetPixelShaderConstantB \
        GetPixelShaderConstantB DrawRectPatch DrawTriPatch DeletePatch CreateQuery"),
    ("IDirect3DSurface9", "GetDevice SetPrivateData GetPrivateData FreePrivateData SetPriority GetPriority PreLoad GetType \
        GetContainer GetDesc LockRect UnlockRect GetDC ReleaseDC"),
    ("IDirect3DTexture9", "GetDevice SetPrivateData GetPrivateData FreePrivateData SetPriority GetPriority PreLoad GetType \
        SetLOD GetLOD GetLevelCount SetAutoGenFilterType GetAutoGenFilterType GenerateMipSubLevels GetLevelDesc \
        GetSurfaceLevel LockRect UnlockRect AddDirtyRect"),
    ("IDirect3DCubeTexture9", "GetDevice SetPrivateData GetPrivateData FreePrivateData SetPriority GetPriority PreLoad GetType \
        SetLOD GetLOD GetLevelCount SetAutoGenFilterType GetAutoGenFilterType GenerateMipSubLevels GetLevelDesc \
        GetCubeMapSurface LockRect UnlockRect AddDirtyRect"),
    ("IDirect3DVolumeTexture9", "GetDevice SetPrivateData GetPrivateData FreePrivateData SetPriority GetPriority PreLoad \
        GetType SetLOD GetLOD GetLevelCount SetAutoGenFilterType GetAutoGenFilterType GenerateMipSubLevels GetLevelDesc \
        GetVolumeLevel LockBox UnlockBox AddDirtyBox"),
    ("IDirect3DVolume9", "GetDevice SetPrivateData GetPrivateData FreePrivateData GetContainer GetDesc LockBox UnlockBox"),
    ("IDirect3DVertexBuffer9", "GetDevice SetPrivateData GetPrivateData FreePrivateData SetPriority GetPriority PreLoad GetType \
        Lock Unlock GetDesc"),
    ("IDirect3DIndexBuffer9", "GetDevice SetPrivateData GetPrivateData FreePrivateData SetPriority GetPriority PreLoad GetType \
        Lock Unlock GetDesc"),
    ("IDirect3DVertexDeclaration9", "GetDevice GetDeclaration"),
    ("IDirect3DVertexShader9", "GetDevice GetFunction"),
    ("IDirect3DPixelShader9", "GetDevice GetFunction"),
    ("IDirect3DStateBlock9", "GetDevice Capture Apply"),
    ("IDirect3DQuery9", "GetDevice GetType GetDataSize Issue GetData"),
    ("IDirect3DSwapChain9", "Present GetFrontBufferData GetBackBuffer GetRasterStatus GetDisplayMode GetDevice \
        GetPresentParameters"),
];

#[derive(Default)]
struct Com {
    tables: Vec<u32>,
    refs: BTreeMap<u32, u32>,
}

fn com() -> &'static mut Com {
    global!(COM: Com = Com { tables: vec![0; INTERFACES.len()], ..Default::default() })
}

fn methods(interface: usize) -> impl Iterator<Item = &'static str> {
    ["QueryInterface", "AddRef", "Release"].into_iter().chain(INTERFACES[interface].1.split_whitespace())
}

/// What to say of a method that is not written.
pub fn missing(slot: u32) -> String {
    let (i, n) = ((slot >> 8) as usize, (slot & 0xff) as usize);
    let method = methods(i).nth(n).unwrap_or("?");
    format!("binlift: the program called {}::{method}, which is not written for the web", INTERFACES[i].0)
}

fn table(name: &str) -> u32 {
    let i = INTERFACES.iter().position(|(n, _)| *n == name).unwrap_or_else(|| die("binlift: no such interface"));
    if com().tables[i] == 0 {
        let count = methods(i).count() as u32;
        let t = alloc(4 * count);
        for (n, method) in methods(i).enumerate() {
            // The three that all share are written once.
            let found = named(&match n {
                0 => "IUnknown_QueryInterface".to_string(),
                1 => "IUnknown_AddRef".to_string(),
                2 => "IUnknown_Release".to_string(),
                _ => format!("{name}_{method}"),
            });
            write(t + 4 * n as u32, if found != 0 { found } else { core::MISSING + (i as u32) * 256 + n as u32 });
        }
        com().tables[i] = t;
    }
    com().tables[i]
}

/// A new object of an interface, with one reference. Its address is its name.
pub fn create(interface: &str) -> u32 {
    let t = table(interface);
    let object = alloc(8);
    write(object, t);
    com().refs.insert(object, 1);
    object
}

/// The interface of an object, by its table.
fn interface(object: u32) -> &'static str {
    let table: u32 = read(object);
    com().tables.iter().position(|t| *t == table).map_or("", |i| INTERFACES[i].0)
}

/// How many references the program has.
pub fn references(object: u32) -> u32 {
    com().refs.get(&counted(object)).copied().unwrap_or(0)
}

/// Some objects are parts of others, which have the count.
fn counted(object: u32) -> u32 {
    crate::d3d9::counted(crate::dsound::counted(crate::quartz::counted(object)))
}

pub fn add_ref(object: u32) -> u32 {
    let n = com().refs.entry(counted(object)).or_insert(0);
    *n += 1;
    *n
}

/// Return a reference to `object` through `to`.
pub fn give(to: u32, object: u32) {
    add_ref(object);
    write(to, object);
}

// Objects are kept, since programs of the time used what they had released, but
// what is scarce is given back: the voices of sound buffers, and what the
// resources of Direct3D 9 hold.
//= i32 IUnknown_AddRef(ptr)
#[no_mangle]
pub extern "C" fn x_IUnknown_AddRef(object: u32) -> i32 {
    add_ref(object) as i32
}
//= i32 IUnknown_Release(ptr)
#[no_mangle]
pub extern "C" fn x_IUnknown_Release(object: u32) -> i32 {
    let object = counted(object);
    let n = com().refs.entry(object).or_insert(0);
    let had = std::mem::replace(n, n.saturating_sub(1));
    let left = *n;
    if had == 1 {
        crate::dsound::released(object);
        crate::wmv::released(object);
        crate::d3d9::released(object);
    }
    left as i32
}
//= i32 IUnknown_QueryInterface(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_IUnknown_QueryInterface(object: u32, iid: u32, to: u32) -> i32 {
    // The interfaces that sound buffers have besides their own.
    let other = match read::<u32>(iid) {
        0x279a_fa86 => Some(crate::dsound::space(object)),
        0x279a_fa84 => Some(crate::dsound::listener()),
        0x9640_6bda if interface(object) == "IWMSyncReader" => Some(crate::wmv::header(object)),
        // Itself: as `IUnknown`, or as DirectSound's and DirectInput's own.
        0 | 0xe7b2_fb72 | 0x6825_a449 | 0x279a_fa83 | 0x279a_fa85 | 0xc50a_7e93 | 0xbf79_8030 | 0x54d4_1080 | 0x15e6_5ec0 => Some(object),
        id if crate::quartz::part(object, id).is_some() => crate::quartz::part(object, id),
        id => crate::d3d9::answers(interface(object), id).then_some(object),
    };
    match other {
        Some(o) => {
            give(to, o);
            0
        }
        None => {
            put(to, 0u32);
            0x8000_4002u32 as i32
        }
    }
}
