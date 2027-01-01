//! ole32's making of objects, and DirectShow as far as playing a video: no
//! picture or sound comes of it, and each one is over as soon as it is run. The
//! program is told so as Windows would, by the message it asked for and an event
//! of completion, so that it goes on to what follows its videos.

use crate::com;
use crate::core::{global, *};
use std::collections::BTreeMap;

/// The interfaces of a graph of filters, the first of which has the count of
/// references.
const PARTS: [(&str, &[u32]); 5] = [
    ("IGraphBuilder", &[0x56a8_689f, 0x56a8_68a9]),
    ("IMediaControl", &[0x56a8_68b1]),
    ("IMediaEventEx", &[0x56a8_68b6, 0x56a8_68c0]),
    ("IVideoWindow", &[0x56a8_68b4]),
    ("IMediaSeeking", &[0x36b7_3880]),
];

#[derive(Default)]
struct Graph {
    parts: Vec<u32>,
    state: u32,
    /// An event of completion is waiting.
    finished: bool,
    /// Window, message and its last parameter.
    notify: (u32, u32, u32),
}

#[derive(Default)]
struct Graphs {
    all: BTreeMap<u32, Graph>,
    /// The graph that each interface is a part of.
    of: BTreeMap<u32, u32>,
}

fn graphs() -> &'static mut Graphs {
    global!(GRAPHS: Graphs = Graphs::default())
}

fn graph(part: u32) -> &'static mut Graph {
    let first = counted(part);
    graphs().all.get_mut(&first).unwrap_or_else(|| die("binlift: not a graph of filters"))
}

/// The object whose references those of `object` are.
pub fn counted(object: u32) -> u32 {
    graphs().of.get(&object).copied().unwrap_or(object)
}

/// The interface with this identifier of the graph that `object` is a part of.
pub fn part(object: u32, iid: u32) -> Option<u32> {
    let g = graphs().all.get(&counted(object))?;
    Some(g.parts[PARTS.iter().position(|(_, ids)| ids.contains(&iid))?])
}

fn new_graph() -> u32 {
    let parts: Vec<u32> = PARTS.iter().map(|(name, _)| com::create(name)).collect();
    let first = parts[0];
    graphs().of.extend(parts.iter().map(|p| (*p, first)));
    graphs().all.insert(first, Graph { parts, ..Default::default() });
    first
}

fn tell(g: &Graph) {
    let (window, message, data) = g.notify;
    if window != 0 {
        crate::user::x_PostMessageA(window, message, 0, data);
    }
}

//= i32 CoInitialize(ptr) => 0
//= void CoUninitialize() => 0
//= i32 CoCreateInstance(ptr, ptr, i32, ptr, ptr)
#[no_mangle]
pub extern "C" fn x_CoCreateInstance(class: u32, _outer: u32, _context: u32, iid: u32, to: u32) -> i32 {
    put(to, 0u32);
    if let Some(result) = crate::ddraw::instance(read(class), iid, to) {
        return result as i32;
    }
    let object = match read::<u32>(class) {
        // The graph of filters, and the one without a thread.
        0xe436_ebb3 | 0xe436_ebb8 => new_graph(),
        // DirectSound, and DirectSound 8.
        0x47d4_d946 | 0x3901_cc3f => crate::dsound::device(),
        // Game Explorer, which the games of Windows 7 ask of parental controls.
        0x9a5e_a990 => com::create("IGameExplorer"),
        _ => return 0x8004_0154u32 as i32,
    };
    let result = com::x_IUnknown_QueryInterface(object, iid, to);
    com::x_IUnknown_Release(object);
    result
}
//= void CoTaskMemFree(ptr)
#[no_mangle]
pub extern "C" fn x_CoTaskMemFree(p: u32) {
    free(p);
}
/// The name of a number as wide characters, with the zero.
fn spelled(id: u32) -> Vec<u16> {
    let b = bytes(id + 8, 8).to_vec();
    let text = format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        read::<u32>(id), read::<u16>(id + 4), read::<u16>(id + 6), b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]
    );
    text.bytes().map(u16::from).chain([0]).collect()
}
//= i32 StringFromCLSID(ptr, ptr)
#[no_mangle]
pub extern "C" fn x_StringFromCLSID(id: u32, to: u32) -> i32 {
    let out = alloc(78);
    spelled(id).into_iter().enumerate().for_each(|(i, c)| write(out + 2 * i as u32, c));
    write(to, out);
    0
}
//= i32 StringFromGUID2(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_StringFromGUID2(id: u32, to: u32, room: i32) -> i32 {
    if room < 39 {
        return 0;
    }
    spelled(id).into_iter().enumerate().for_each(|(i, c)| write(to + 2 * i as u32, c));
    39
}

// ---- What a graph does ---------------------------------------------------------

//= i32 IMediaControl_Run(ptr)
#[no_mangle]
pub extern "C" fn x_IMediaControl_Run(this: u32) -> i32 {
    let g = graph(this);
    (g.state, g.finished) = (2, true);
    tell(g);
    0
}
//= i32 IMediaControl_Pause(ptr)
#[no_mangle]
pub extern "C" fn x_IMediaControl_Pause(this: u32) -> i32 {
    graph(this).state = 1;
    0
}
//= i32 IMediaControl_Stop|IMediaControl_StopWhenReady(ptr) = x_IMediaControl_Stop
#[no_mangle]
pub extern "C" fn x_IMediaControl_Stop(this: u32) -> i32 {
    graph(this).state = 0;
    0
}
//= i32 IMediaControl_GetState(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IMediaControl_GetState(this: u32, _timeout: u32, to: u32) -> i32 {
    write(to, graph(this).state);
    0
}
//= i32 IMediaEventEx_GetEvent(ptr, ptr, ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x_IMediaEventEx_GetEvent(this: u32, code: u32, first: u32, second: u32, _timeout: u32) -> i32 {
    if !std::mem::replace(&mut graph(this).finished, false) {
        return 0x8000_4004u32 as i32;
    }
    write(code, 1u32);
    write(first, 0u32);
    write(second, 0u32);
    0
}
//= i32 IMediaEventEx_WaitForCompletion(ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x_IMediaEventEx_WaitForCompletion(_this: u32, _timeout: u32, code: u32) -> i32 {
    write(code, 1u32);
    0
}
//= i32 IMediaEventEx_SetNotifyWindow(ptr, i32, i32, i32)
#[no_mangle]
pub extern "C" fn x_IMediaEventEx_SetNotifyWindow(this: u32, window: u32, message: u32, data: u32) -> i32 {
    let g = graph(this);
    g.notify = (window, message, data);
    if g.finished {
        tell(g);
    }
    0
}

// Success for what changes nothing here, and else that it is not there.
//= i32 IGraphBuilder_AddFilter(ptr, ptr, ptr) => -2147467263
//= i32 IGraphBuilder_RemoveFilter(ptr, ptr) => -2147467263
//= i32 IGraphBuilder_EnumFilters(ptr, ptr) => -2147467263
//= i32 IGraphBuilder_FindFilterByName(ptr, ptr, ptr) => -2147467263
//= i32 IGraphBuilder_ConnectDirect(ptr, ptr, ptr, ptr) => -2147467263
//= i32 IGraphBuilder_Reconnect(ptr, ptr) => -2147467263
//= i32 IGraphBuilder_Disconnect(ptr, ptr) => -2147467263
//= i32 IGraphBuilder_SetDefaultSyncSource(ptr) => 0
//= i32 IGraphBuilder_Connect(ptr, ptr, ptr) => -2147467263
//= i32 IGraphBuilder_Render(ptr, ptr) => -2147467263
//= i32 IGraphBuilder_RenderFile(ptr, ptr, ptr) => 0
//= i32 IGraphBuilder_AddSourceFilter(ptr, ptr, ptr, ptr) => -2147467263
//= i32 IGraphBuilder_SetLogFile(ptr, ptr) => 0
//= i32 IGraphBuilder_Abort(ptr) => 0
//= i32 IGraphBuilder_ShouldOperationContinue(ptr) => 0
//= i32 IMediaControl_GetTypeInfoCount(ptr, ptr) => -2147467263
//= i32 IMediaControl_GetTypeInfo(ptr, ptr, ptr, ptr) => -2147467263
//= i32 IMediaControl_GetIDsOfNames(ptr, ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IMediaControl_Invoke(ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IMediaControl_RenderFile(ptr, ptr) => 0
//= i32 IMediaControl_AddSourceFilter(ptr, ptr, ptr) => -2147467263
//= i32 IMediaControl_get_FilterCollection(ptr, ptr) => -2147467263
//= i32 IMediaControl_get_RegFilterCollection(ptr, ptr) => -2147467263
//= i32 IMediaEventEx_GetTypeInfoCount(ptr, ptr) => -2147467263
//= i32 IMediaEventEx_GetTypeInfo(ptr, ptr, ptr, ptr) => -2147467263
//= i32 IMediaEventEx_GetIDsOfNames(ptr, ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IMediaEventEx_Invoke(ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IMediaEventEx_GetEventHandle(ptr, ptr) => -2147467263
//= i32 IMediaEventEx_CancelDefaultHandling(ptr, ptr) => 0
//= i32 IMediaEventEx_RestoreDefaultHandling(ptr, ptr) => 0
//= i32 IMediaEventEx_FreeEventParams(ptr, ptr, ptr, ptr) => 0
//= i32 IMediaEventEx_SetNotifyFlags(ptr, ptr) => 0
//= i32 IMediaEventEx_GetNotifyFlags(ptr, ptr) => -2147467263
//= i32 IVideoWindow_GetTypeInfoCount(ptr, ptr) => -2147467263
//= i32 IVideoWindow_GetTypeInfo(ptr, ptr, ptr, ptr) => -2147467263
//= i32 IVideoWindow_GetIDsOfNames(ptr, ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IVideoWindow_Invoke(ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_Caption(ptr, ptr) => 0
//= i32 IVideoWindow_get_Caption(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_WindowStyle(ptr, ptr) => 0
//= i32 IVideoWindow_get_WindowStyle(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_WindowStyleEx(ptr, ptr) => 0
//= i32 IVideoWindow_get_WindowStyleEx(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_AutoShow(ptr, ptr) => 0
//= i32 IVideoWindow_get_AutoShow(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_WindowState(ptr, ptr) => 0
//= i32 IVideoWindow_get_WindowState(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_BackgroundPalette(ptr, ptr) => 0
//= i32 IVideoWindow_get_BackgroundPalette(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_Visible(ptr, ptr) => 0
//= i32 IVideoWindow_get_Visible(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_Left(ptr, ptr) => 0
//= i32 IVideoWindow_get_Left(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_Width(ptr, ptr) => 0
//= i32 IVideoWindow_get_Width(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_Top(ptr, ptr) => 0
//= i32 IVideoWindow_get_Top(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_Height(ptr, ptr) => 0
//= i32 IVideoWindow_get_Height(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_Owner(ptr, ptr) => 0
//= i32 IVideoWindow_get_Owner(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_MessageDrain(ptr, ptr) => 0
//= i32 IVideoWindow_get_MessageDrain(ptr, ptr) => -2147467263
//= i32 IVideoWindow_get_BorderColor(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_BorderColor(ptr, ptr) => 0
//= i32 IVideoWindow_get_FullScreenMode(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_FullScreenMode(ptr, ptr) => 0
//= i32 IVideoWindow_SetWindowForeground(ptr, ptr) => 0
//= i32 IVideoWindow_NotifyOwnerMessage(ptr, ptr, ptr, ptr, ptr) => 0
//= i32 IVideoWindow_SetWindowPosition(ptr, ptr, ptr, ptr, ptr) => 0
//= i32 IVideoWindow_GetWindowPosition(ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IVideoWindow_GetMinIdealImageSize(ptr, ptr, ptr) => -2147467263
//= i32 IVideoWindow_GetMaxIdealImageSize(ptr, ptr, ptr) => -2147467263
//= i32 IVideoWindow_GetRestorePosition(ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IVideoWindow_HideCursor(ptr, ptr) => 0
//= i32 IVideoWindow_IsCursorHidden(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_GetCapabilities(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_CheckCapabilities(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_IsFormatSupported(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_QueryPreferredFormat(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_GetTimeFormat(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_IsUsingTimeFormat(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_SetTimeFormat(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_GetDuration(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_GetStopPosition(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_GetCurrentPosition(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_ConvertTimeFormat(ptr, ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IMediaSeeking_SetPositions(ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IMediaSeeking_GetPositions(ptr, ptr, ptr) => -2147467263
//= i32 IMediaSeeking_GetAvailable(ptr, ptr, ptr) => -2147467263
//= i32 IMediaSeeking_SetRate(ptr, ptr, ptr) => -2147467263
//= i32 IMediaSeeking_GetRate(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_GetPreroll(ptr, ptr) => -2147467263
