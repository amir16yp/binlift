//! COM objects as the program sees them: in its memory, beginning with a table
//! of functions in the order of the interface.

use crate::core::{self, global, *};
use std::collections::BTreeMap;

/// The interfaces and their methods after `QueryInterface`, `AddRef` and
/// `Release`.
pub const INTERFACES: [(&str, &str); 11] = [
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
];

#[derive(Default)]
struct Com {
    tables: [u32; INTERFACES.len()],
    refs: BTreeMap<u32, u32>,
}

fn com() -> &'static mut Com {
    global!(COM: Com = Com::default())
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

pub fn add_ref(object: u32) -> u32 {
    let n = com().refs.entry(crate::dsound::counted(object)).or_insert(0);
    *n += 1;
    *n
}

/// Return a reference to `object` through `to`.
pub fn give(to: u32, object: u32) {
    add_ref(object);
    write(to, object);
}

// Objects are kept, since programs of the time used what they had released, but
// what is scarce, the voices of sound buffers, is given back.
//= i32 IUnknown_AddRef(ptr)
#[no_mangle]
pub extern "C" fn x_IUnknown_AddRef(object: u32) -> i32 {
    add_ref(object) as i32
}
//= i32 IUnknown_Release(ptr)
#[no_mangle]
pub extern "C" fn x_IUnknown_Release(object: u32) -> i32 {
    let object = crate::dsound::counted(object);
    let n = com().refs.entry(object).or_insert(0);
    *n = n.saturating_sub(1);
    let left = *n;
    if left == 0 {
        crate::dsound::released(object);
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
        0x6825_a449 => Some(object),
        _ => None,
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
