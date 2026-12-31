// The functions of SDL 2 that are passed on as they are, after `sdl2.c`, which
// says what a handle is. Made from the declarations of SDL's headers.
//= i32 SDL_HasEvents(i32, i32) = sdl_SDL_HasEvents
int sdl_SDL_HasEvents(uint32_t a0, uint32_t a1) { return SDL_HasEvents(a0, a1); }
//= i32 SDL_HasEvent(i32) = sdl_SDL_HasEvent
int sdl_SDL_HasEvent(uint32_t a0) { return SDL_HasEvent(a0); }
//= void SDL_FlushEvents(i32, i32) = sdl_SDL_FlushEvents
void sdl_SDL_FlushEvents(uint32_t a0, uint32_t a1) { SDL_FlushEvents(a0, a1); }
//= void SDL_FlushEvent(i32) = sdl_SDL_FlushEvent
void sdl_SDL_FlushEvent(uint32_t a0) { SDL_FlushEvent(a0); }
//= i8 SDL_EventState(i32, i32) = sdl_SDL_EventState
uint8_t sdl_SDL_EventState(uint32_t a0, int a1) { return SDL_EventState(a0, a1); }
//= i32 SDL_RegisterEvents(i32) = sdl_SDL_RegisterEvents
uint32_t sdl_SDL_RegisterEvents(int a0) { return SDL_RegisterEvents(a0); }
//= void SDL_StartTextInput() = sdl_SDL_StartTextInput
void sdl_SDL_StartTextInput(void) { SDL_StartTextInput(); }
//= void SDL_StopTextInput() = sdl_SDL_StopTextInput
void sdl_SDL_StopTextInput(void) { SDL_StopTextInput(); }
//= i32 SDL_IsTextInputActive() = sdl_SDL_IsTextInputActive
int sdl_SDL_IsTextInputActive(void) { return SDL_IsTextInputActive(); }
//= void SDL_SetTextInputRect(ptr) = sdl_SDL_SetTextInputRect
void sdl_SDL_SetTextInputRect(void * a0) { SDL_SetTextInputRect(a0); }
//= i32 SDL_HasScreenKeyboardSupport() = sdl_SDL_HasScreenKeyboardSupport
int sdl_SDL_HasScreenKeyboardSupport(void) { return SDL_HasScreenKeyboardSupport(); }
//= i32 SDL_IsScreenKeyboardShown(i32) = sdl_SDL_IsScreenKeyboardShown
int sdl_SDL_IsScreenKeyboardShown(uint32_t a0) { return SDL_IsScreenKeyboardShown(BACK(a0)); }
//= i32 SDL_GetKeyFromScancode(i32) = sdl_SDL_GetKeyFromScancode
int sdl_SDL_GetKeyFromScancode(int a0) { return SDL_GetKeyFromScancode(a0); }
//= i32 SDL_GetScancodeFromKey(i32) = sdl_SDL_GetScancodeFromKey
int sdl_SDL_GetScancodeFromKey(int a0) { return SDL_GetScancodeFromKey(a0); }
//= i32 SDL_GetScancodeName(i32) = sdl_SDL_GetScancodeName
uint32_t sdl_SDL_GetScancodeName(int a0) { return bl_sdl_text(SDL_GetScancodeName(a0)); }
//= i32 SDL_GetKeyName(i32) = sdl_SDL_GetKeyName
uint32_t sdl_SDL_GetKeyName(int a0) { return bl_sdl_text(SDL_GetKeyName(a0)); }
//= i32 SDL_GetScancodeFromName(ptr) = sdl_SDL_GetScancodeFromName
int sdl_SDL_GetScancodeFromName(void * a0) { return SDL_GetScancodeFromName(a0); }
//= i32 SDL_GetKeyFromName(ptr) = sdl_SDL_GetKeyFromName
int sdl_SDL_GetKeyFromName(void * a0) { return SDL_GetKeyFromName(a0); }
//= i32 SDL_GetModState() = sdl_SDL_GetModState
int sdl_SDL_GetModState(void) { return SDL_GetModState(); }
//= void SDL_SetModState(i32) = sdl_SDL_SetModState
void sdl_SDL_SetModState(int a0) { SDL_SetModState(a0); }
//= i32 SDL_GetMouseState(ptr, ptr) = sdl_SDL_GetMouseState
uint32_t sdl_SDL_GetMouseState(void * a0, void * a1) { return SDL_GetMouseState(a0, a1); }
//= i32 SDL_GetGlobalMouseState(ptr, ptr) = sdl_SDL_GetGlobalMouseState
uint32_t sdl_SDL_GetGlobalMouseState(void * a0, void * a1) { return SDL_GetGlobalMouseState(a0, a1); }
//= i32 SDL_GetRelativeMouseState(ptr, ptr) = sdl_SDL_GetRelativeMouseState
uint32_t sdl_SDL_GetRelativeMouseState(void * a0, void * a1) { return SDL_GetRelativeMouseState(a0, a1); }
//= i32 SDL_SetRelativeMouseMode(i32) = sdl_SDL_SetRelativeMouseMode
int sdl_SDL_SetRelativeMouseMode(int a0) { return SDL_SetRelativeMouseMode(a0); }
//= i32 SDL_GetRelativeMouseMode() = sdl_SDL_GetRelativeMouseMode
int sdl_SDL_GetRelativeMouseMode(void) { return SDL_GetRelativeMouseMode(); }
//= i32 SDL_CaptureMouse(i32) = sdl_SDL_CaptureMouse
int sdl_SDL_CaptureMouse(int a0) { return SDL_CaptureMouse(a0); }
//= void SDL_WarpMouseInWindow(i32, i32, i32) = sdl_SDL_WarpMouseInWindow
void sdl_SDL_WarpMouseInWindow(uint32_t a0, int a1, int a2) { SDL_WarpMouseInWindow(BACK(a0), a1, a2); }
//= i32 SDL_WarpMouseGlobal(i32, i32) = sdl_SDL_WarpMouseGlobal
int sdl_SDL_WarpMouseGlobal(int a0, int a1) { return SDL_WarpMouseGlobal(a0, a1); }
//= i32 SDL_ShowCursor(i32) = sdl_SDL_ShowCursor
int sdl_SDL_ShowCursor(int a0) { return SDL_ShowCursor(a0); }
//= i32 SDL_GetNumTouchDevices() = sdl_SDL_GetNumTouchDevices
int sdl_SDL_GetNumTouchDevices(void) { return SDL_GetNumTouchDevices(); }
//= i32 SDL_GetTouchDevice(i32) = sdl_SDL_GetTouchDevice
int sdl_SDL_GetTouchDevice(int a0) { return SDL_GetTouchDevice(a0); }
//= i32 SDL_GetNumTouchFingers(i32) = sdl_SDL_GetNumTouchFingers
int sdl_SDL_GetNumTouchFingers(int a0) { return SDL_GetNumTouchFingers(a0); }
//= i32 SDL_RecordGesture(i32) = sdl_SDL_RecordGesture
int sdl_SDL_RecordGesture(int a0) { return SDL_RecordGesture(a0); }
//= void SDL_ResetKeyboard() = sdl_SDL_ResetKeyboard
void sdl_SDL_ResetKeyboard(void) { SDL_ResetKeyboard(); }
//= void SDL_ClearComposition() = sdl_SDL_ClearComposition
void sdl_SDL_ClearComposition(void) { SDL_ClearComposition(); }
//= i32 SDL_IsTextInputShown() = sdl_SDL_IsTextInputShown
int sdl_SDL_IsTextInputShown(void) { return SDL_IsTextInputShown(); }
//= i32 SDL_GetTouchDeviceType(i32) = sdl_SDL_GetTouchDeviceType
int sdl_SDL_GetTouchDeviceType(int a0) { return SDL_GetTouchDeviceType(a0); }
//= i32 SDL_GetTouchName(i32) = sdl_SDL_GetTouchName
uint32_t sdl_SDL_GetTouchName(int a0) { return bl_sdl_text(SDL_GetTouchName(a0)); }
//= i32 SDL_SetThreadPriority(i32) = sdl_SDL_SetThreadPriority
int sdl_SDL_SetThreadPriority(int a0) { return SDL_SetThreadPriority(a0); }
//= i32 SDL_AtomicGet(ptr) = sdl_SDL_AtomicGet
int sdl_SDL_AtomicGet(void * a0) { return SDL_AtomicGet(a0); }
//= i32 SDL_AtomicSet(ptr, i32) = sdl_SDL_AtomicSet
int sdl_SDL_AtomicSet(void * a0, int a1) { return SDL_AtomicSet(a0, a1); }
//= i32 SDL_AtomicAdd(ptr, i32) = sdl_SDL_AtomicAdd
int sdl_SDL_AtomicAdd(void * a0, int a1) { return SDL_AtomicAdd(a0, a1); }
//= i32 SDL_AtomicCAS(ptr, i32, i32) = sdl_SDL_AtomicCAS
int sdl_SDL_AtomicCAS(void * a0, int a1, int a2) { return SDL_AtomicCAS(a0, a1, a2); }
//= i32 SDL_AtomicTryLock(ptr) = sdl_SDL_AtomicTryLock
int sdl_SDL_AtomicTryLock(void * a0) { return SDL_AtomicTryLock(a0); }
//= void SDL_AtomicLock(ptr) = sdl_SDL_AtomicLock
void sdl_SDL_AtomicLock(void * a0) { SDL_AtomicLock(a0); }
//= void SDL_AtomicUnlock(ptr) = sdl_SDL_AtomicUnlock
void sdl_SDL_AtomicUnlock(void * a0) { SDL_AtomicUnlock(a0); }
//= void SDL_TLSCleanup() = sdl_SDL_TLSCleanup
void sdl_SDL_TLSCleanup(void) { SDL_TLSCleanup(); }
//= void SDL_MemoryBarrierReleaseFunction() = sdl_SDL_MemoryBarrierReleaseFunction
void sdl_SDL_MemoryBarrierReleaseFunction(void) { SDL_MemoryBarrierReleaseFunction(); }
//= void SDL_MemoryBarrierAcquireFunction() = sdl_SDL_MemoryBarrierAcquireFunction
void sdl_SDL_MemoryBarrierAcquireFunction(void) { SDL_MemoryBarrierAcquireFunction(); }
//= i32 SDL_GetNumRenderDrivers() = sdl_SDL_GetNumRenderDrivers
int sdl_SDL_GetNumRenderDrivers(void) { return SDL_GetNumRenderDrivers(); }
//= i32 SDL_CreateRenderer(i32, i32, i32) = sdl_SDL_CreateRenderer
uint32_t sdl_SDL_CreateRenderer(uint32_t a0, int a1, uint32_t a2) { return HANDLE(SDL_CreateRenderer(BACK(a0), a1, a2)); }
//= i32 SDL_GetRenderer(i32) = sdl_SDL_GetRenderer
uint32_t sdl_SDL_GetRenderer(uint32_t a0) { return HANDLE(SDL_GetRenderer(BACK(a0))); }
//= void SDL_DestroyRenderer(i32) = sdl_SDL_DestroyRenderer
void sdl_SDL_DestroyRenderer(uint32_t a0) { SDL_DestroyRenderer(BACK(a0)); }
//= i32 SDL_RenderSetLogicalSize(i32, i32, i32) = sdl_SDL_RenderSetLogicalSize
int sdl_SDL_RenderSetLogicalSize(uint32_t a0, int a1, int a2) { return SDL_RenderSetLogicalSize(BACK(a0), a1, a2); }
//= void SDL_RenderGetLogicalSize(i32, ptr, ptr) = sdl_SDL_RenderGetLogicalSize
void sdl_SDL_RenderGetLogicalSize(uint32_t a0, void * a1, void * a2) { SDL_RenderGetLogicalSize(BACK(a0), a1, a2); }
//= i32 SDL_GetRendererOutputSize(i32, ptr, ptr) = sdl_SDL_GetRendererOutputSize
int sdl_SDL_GetRendererOutputSize(uint32_t a0, void * a1, void * a2) { return SDL_GetRendererOutputSize(BACK(a0), a1, a2); }
//= i32 SDL_RenderSetViewport(i32, ptr) = sdl_SDL_RenderSetViewport
int sdl_SDL_RenderSetViewport(uint32_t a0, void * a1) { return SDL_RenderSetViewport(BACK(a0), a1); }
//= void SDL_RenderGetViewport(i32, ptr) = sdl_SDL_RenderGetViewport
void sdl_SDL_RenderGetViewport(uint32_t a0, void * a1) { SDL_RenderGetViewport(BACK(a0), a1); }
//= i32 SDL_RenderSetClipRect(i32, ptr) = sdl_SDL_RenderSetClipRect
int sdl_SDL_RenderSetClipRect(uint32_t a0, void * a1) { return SDL_RenderSetClipRect(BACK(a0), a1); }
//= void SDL_RenderGetClipRect(i32, ptr) = sdl_SDL_RenderGetClipRect
void sdl_SDL_RenderGetClipRect(uint32_t a0, void * a1) { SDL_RenderGetClipRect(BACK(a0), a1); }
//= i32 SDL_RenderIsClipEnabled(i32) = sdl_SDL_RenderIsClipEnabled
int sdl_SDL_RenderIsClipEnabled(uint32_t a0) { return SDL_RenderIsClipEnabled(BACK(a0)); }
//= i32 SDL_RenderSetScale(i32, float, float) = sdl_SDL_RenderSetScale
int sdl_SDL_RenderSetScale(uint32_t a0, float a1, float a2) { return SDL_RenderSetScale(BACK(a0), a1, a2); }
//= void SDL_RenderGetScale(i32, ptr, ptr) = sdl_SDL_RenderGetScale
void sdl_SDL_RenderGetScale(uint32_t a0, void * a1, void * a2) { SDL_RenderGetScale(BACK(a0), a1, a2); }
//= i32 SDL_SetRenderDrawColor(i32, i8, i8, i8, i8) = sdl_SDL_SetRenderDrawColor
int sdl_SDL_SetRenderDrawColor(uint32_t a0, uint8_t a1, uint8_t a2, uint8_t a3, uint8_t a4) { return SDL_SetRenderDrawColor(BACK(a0), a1, a2, a3, a4); }
//= i32 SDL_GetRenderDrawColor(i32, ptr, ptr, ptr, ptr) = sdl_SDL_GetRenderDrawColor
int sdl_SDL_GetRenderDrawColor(uint32_t a0, void * a1, void * a2, void * a3, void * a4) { return SDL_GetRenderDrawColor(BACK(a0), a1, a2, a3, a4); }
//= i32 SDL_SetRenderDrawBlendMode(i32, i32) = sdl_SDL_SetRenderDrawBlendMode
int sdl_SDL_SetRenderDrawBlendMode(uint32_t a0, int a1) { return SDL_SetRenderDrawBlendMode(BACK(a0), a1); }
//= i32 SDL_GetRenderDrawBlendMode(i32, ptr) = sdl_SDL_GetRenderDrawBlendMode
int sdl_SDL_GetRenderDrawBlendMode(uint32_t a0, void * a1) { return SDL_GetRenderDrawBlendMode(BACK(a0), a1); }
//= i32 SDL_RenderTargetSupported(i32) = sdl_SDL_RenderTargetSupported
int sdl_SDL_RenderTargetSupported(uint32_t a0) { return SDL_RenderTargetSupported(BACK(a0)); }
//= i32 SDL_SetRenderTarget(i32, i32) = sdl_SDL_SetRenderTarget
int sdl_SDL_SetRenderTarget(uint32_t a0, uint32_t a1) { return SDL_SetRenderTarget(BACK(a0), BACK(a1)); }
//= i32 SDL_GetRenderTarget(i32) = sdl_SDL_GetRenderTarget
uint32_t sdl_SDL_GetRenderTarget(uint32_t a0) { return HANDLE(SDL_GetRenderTarget(BACK(a0))); }
//= i32 SDL_RenderClear(i32) = sdl_SDL_RenderClear
int sdl_SDL_RenderClear(uint32_t a0) { return SDL_RenderClear(BACK(a0)); }
//= i32 SDL_RenderDrawPoints(i32, ptr, i32) = sdl_SDL_RenderDrawPoints
int sdl_SDL_RenderDrawPoints(uint32_t a0, void * a1, int a2) { return SDL_RenderDrawPoints(BACK(a0), a1, a2); }
//= i32 SDL_RenderDrawPoint(i32, i32, i32) = sdl_SDL_RenderDrawPoint
int sdl_SDL_RenderDrawPoint(uint32_t a0, int a1, int a2) { return SDL_RenderDrawPoint(BACK(a0), a1, a2); }
//= i32 SDL_RenderDrawLines(i32, ptr, i32) = sdl_SDL_RenderDrawLines
int sdl_SDL_RenderDrawLines(uint32_t a0, void * a1, int a2) { return SDL_RenderDrawLines(BACK(a0), a1, a2); }
//= i32 SDL_RenderDrawLine(i32, i32, i32, i32, i32) = sdl_SDL_RenderDrawLine
int sdl_SDL_RenderDrawLine(uint32_t a0, int a1, int a2, int a3, int a4) { return SDL_RenderDrawLine(BACK(a0), a1, a2, a3, a4); }
//= i32 SDL_RenderFillRect(i32, ptr) = sdl_SDL_RenderFillRect
int sdl_SDL_RenderFillRect(uint32_t a0, void * a1) { return SDL_RenderFillRect(BACK(a0), a1); }
//= i32 SDL_RenderFillRects(i32, ptr, i32) = sdl_SDL_RenderFillRects
int sdl_SDL_RenderFillRects(uint32_t a0, void * a1, int a2) { return SDL_RenderFillRects(BACK(a0), a1, a2); }
//= i32 SDL_RenderDrawRect(i32, ptr) = sdl_SDL_RenderDrawRect
int sdl_SDL_RenderDrawRect(uint32_t a0, void * a1) { return SDL_RenderDrawRect(BACK(a0), a1); }
//= i32 SDL_RenderDrawRects(i32, ptr, i32) = sdl_SDL_RenderDrawRects
int sdl_SDL_RenderDrawRects(uint32_t a0, void * a1, int a2) { return SDL_RenderDrawRects(BACK(a0), a1, a2); }
//= i32 SDL_RenderCopy(i32, i32, ptr, ptr) = sdl_SDL_RenderCopy
int sdl_SDL_RenderCopy(uint32_t a0, uint32_t a1, void * a2, void * a3) { return SDL_RenderCopy(BACK(a0), BACK(a1), a2, a3); }
//= i32 SDL_RenderCopyEx(i32, i32, ptr, ptr, double, ptr, i32) = sdl_SDL_RenderCopyEx
int sdl_SDL_RenderCopyEx(uint32_t a0, uint32_t a1, void * a2, void * a3, double a4, void * a5, int a6) { return SDL_RenderCopyEx(BACK(a0), BACK(a1), a2, a3, a4, a5, a6); }
//= void SDL_RenderPresent(i32) = sdl_SDL_RenderPresent
void sdl_SDL_RenderPresent(uint32_t a0) { SDL_RenderPresent(BACK(a0)); }
//= i32 SDL_RenderReadPixels(i32, ptr, i32, ptr, i32) = sdl_SDL_RenderReadPixels
int sdl_SDL_RenderReadPixels(uint32_t a0, void * a1, uint32_t a2, void * a3, int a4) { return SDL_RenderReadPixels(BACK(a0), a1, a2, a3, a4); }
//= i32 SDL_CreateTexture(i32, i32, i32, i32, i32) = sdl_SDL_CreateTexture
uint32_t sdl_SDL_CreateTexture(uint32_t a0, uint32_t a1, int a2, int a3, int a4) { return HANDLE(SDL_CreateTexture(BACK(a0), a1, a2, a3, a4)); }
//= void SDL_DestroyTexture(i32) = sdl_SDL_DestroyTexture
void sdl_SDL_DestroyTexture(uint32_t a0) { SDL_DestroyTexture(BACK(a0)); }
//= i32 SDL_QueryTexture(i32, ptr, ptr, ptr, ptr) = sdl_SDL_QueryTexture
int sdl_SDL_QueryTexture(uint32_t a0, void * a1, void * a2, void * a3, void * a4) { return SDL_QueryTexture(BACK(a0), a1, a2, a3, a4); }
//= i32 SDL_SetTextureColorMod(i32, i8, i8, i8) = sdl_SDL_SetTextureColorMod
int sdl_SDL_SetTextureColorMod(uint32_t a0, uint8_t a1, uint8_t a2, uint8_t a3) { return SDL_SetTextureColorMod(BACK(a0), a1, a2, a3); }
//= i32 SDL_GetTextureColorMod(i32, ptr, ptr, ptr) = sdl_SDL_GetTextureColorMod
int sdl_SDL_GetTextureColorMod(uint32_t a0, void * a1, void * a2, void * a3) { return SDL_GetTextureColorMod(BACK(a0), a1, a2, a3); }
//= i32 SDL_SetTextureAlphaMod(i32, i8) = sdl_SDL_SetTextureAlphaMod
int sdl_SDL_SetTextureAlphaMod(uint32_t a0, uint8_t a1) { return SDL_SetTextureAlphaMod(BACK(a0), a1); }
//= i32 SDL_GetTextureAlphaMod(i32, ptr) = sdl_SDL_GetTextureAlphaMod
int sdl_SDL_GetTextureAlphaMod(uint32_t a0, void * a1) { return SDL_GetTextureAlphaMod(BACK(a0), a1); }
//= i32 SDL_SetTextureBlendMode(i32, i32) = sdl_SDL_SetTextureBlendMode
int sdl_SDL_SetTextureBlendMode(uint32_t a0, int a1) { return SDL_SetTextureBlendMode(BACK(a0), a1); }
//= i32 SDL_GetTextureBlendMode(i32, ptr) = sdl_SDL_GetTextureBlendMode
int sdl_SDL_GetTextureBlendMode(uint32_t a0, void * a1) { return SDL_GetTextureBlendMode(BACK(a0), a1); }
//= i32 SDL_UpdateTexture(i32, ptr, ptr, i32) = sdl_SDL_UpdateTexture
int sdl_SDL_UpdateTexture(uint32_t a0, void * a1, void * a2, int a3) { return SDL_UpdateTexture(BACK(a0), a1, a2, a3); }
//= i32 SDL_UpdateYUVTexture(i32, ptr, ptr, i32, ptr, i32, ptr, i32) = sdl_SDL_UpdateYUVTexture
int sdl_SDL_UpdateYUVTexture(uint32_t a0, void * a1, void * a2, int a3, void * a4, int a5, void * a6, int a7) { return SDL_UpdateYUVTexture(BACK(a0), a1, a2, a3, a4, a5, a6, a7); }
//= i32 SDL_GL_BindTexture(i32, ptr, ptr) = sdl_SDL_GL_BindTexture
int sdl_SDL_GL_BindTexture(uint32_t a0, void * a1, void * a2) { return SDL_GL_BindTexture(BACK(a0), a1, a2); }
//= i32 SDL_GL_UnbindTexture(i32) = sdl_SDL_GL_UnbindTexture
int sdl_SDL_GL_UnbindTexture(uint32_t a0) { return SDL_GL_UnbindTexture(BACK(a0)); }
//= void SDL_SetYUVConversionMode(i32) = sdl_SDL_SetYUVConversionMode
void sdl_SDL_SetYUVConversionMode(int a0) { SDL_SetYUVConversionMode(a0); }
//= i32 SDL_GetYUVConversionMode() = sdl_SDL_GetYUVConversionMode
int sdl_SDL_GetYUVConversionMode(void) { return SDL_GetYUVConversionMode(); }
//= i32 SDL_GetYUVConversionModeForResolution(i32, i32) = sdl_SDL_GetYUVConversionModeForResolution
int sdl_SDL_GetYUVConversionModeForResolution(int a0, int a1) { return SDL_GetYUVConversionModeForResolution(a0, a1); }
//= i32 SDL_UpdateNVTexture(i32, ptr, ptr, i32, ptr, i32) = sdl_SDL_UpdateNVTexture
int sdl_SDL_UpdateNVTexture(uint32_t a0, void * a1, void * a2, int a3, void * a4, int a5) { return SDL_UpdateNVTexture(BACK(a0), a1, a2, a3, a4, a5); }
//= i32 SDL_SetTextureScaleMode(i32, i32) = sdl_SDL_SetTextureScaleMode
int sdl_SDL_SetTextureScaleMode(uint32_t a0, int a1) { return SDL_SetTextureScaleMode(BACK(a0), a1); }
//= i32 SDL_GetTextureScaleMode(i32, ptr) = sdl_SDL_GetTextureScaleMode
int sdl_SDL_GetTextureScaleMode(uint32_t a0, void * a1) { return SDL_GetTextureScaleMode(BACK(a0), a1); }
//= i32 SDL_RenderSetIntegerScale(i32, i32) = sdl_SDL_RenderSetIntegerScale
int sdl_SDL_RenderSetIntegerScale(uint32_t a0, int a1) { return SDL_RenderSetIntegerScale(BACK(a0), a1); }
//= i32 SDL_RenderGetIntegerScale(i32) = sdl_SDL_RenderGetIntegerScale
int sdl_SDL_RenderGetIntegerScale(uint32_t a0) { return SDL_RenderGetIntegerScale(BACK(a0)); }
//= i32 SDL_RenderFlush(i32) = sdl_SDL_RenderFlush
int sdl_SDL_RenderFlush(uint32_t a0) { return SDL_RenderFlush(BACK(a0)); }
//= i32 SDL_RenderSetVSync(i32, i32) = sdl_SDL_RenderSetVSync
int sdl_SDL_RenderSetVSync(uint32_t a0, int a1) { return SDL_RenderSetVSync(BACK(a0), a1); }
//= i32 SDL_RenderGetWindow(i32) = sdl_SDL_RenderGetWindow
uint32_t sdl_SDL_RenderGetWindow(uint32_t a0) { return HANDLE(SDL_RenderGetWindow(BACK(a0))); }
//= void SDL_RenderWindowToLogical(i32, i32, i32, ptr, ptr) = sdl_SDL_RenderWindowToLogical
void sdl_SDL_RenderWindowToLogical(uint32_t a0, int a1, int a2, void * a3, void * a4) { SDL_RenderWindowToLogical(BACK(a0), a1, a2, a3, a4); }
//= void SDL_RenderLogicalToWindow(i32, float, float, ptr, ptr) = sdl_SDL_RenderLogicalToWindow
void sdl_SDL_RenderLogicalToWindow(uint32_t a0, float a1, float a2, void * a3, void * a4) { SDL_RenderLogicalToWindow(BACK(a0), a1, a2, a3, a4); }
//= i32 SDL_RenderDrawPointF(i32, float, float) = sdl_SDL_RenderDrawPointF
int sdl_SDL_RenderDrawPointF(uint32_t a0, float a1, float a2) { return SDL_RenderDrawPointF(BACK(a0), a1, a2); }
//= i32 SDL_RenderDrawPointsF(i32, ptr, i32) = sdl_SDL_RenderDrawPointsF
int sdl_SDL_RenderDrawPointsF(uint32_t a0, void * a1, int a2) { return SDL_RenderDrawPointsF(BACK(a0), a1, a2); }
//= i32 SDL_RenderDrawLineF(i32, float, float, float, float) = sdl_SDL_RenderDrawLineF
int sdl_SDL_RenderDrawLineF(uint32_t a0, float a1, float a2, float a3, float a4) { return SDL_RenderDrawLineF(BACK(a0), a1, a2, a3, a4); }
//= i32 SDL_RenderDrawLinesF(i32, ptr, i32) = sdl_SDL_RenderDrawLinesF
int sdl_SDL_RenderDrawLinesF(uint32_t a0, void * a1, int a2) { return SDL_RenderDrawLinesF(BACK(a0), a1, a2); }
//= i32 SDL_RenderDrawRectF(i32, ptr) = sdl_SDL_RenderDrawRectF
int sdl_SDL_RenderDrawRectF(uint32_t a0, void * a1) { return SDL_RenderDrawRectF(BACK(a0), a1); }
//= i32 SDL_RenderDrawRectsF(i32, ptr, i32) = sdl_SDL_RenderDrawRectsF
int sdl_SDL_RenderDrawRectsF(uint32_t a0, void * a1, int a2) { return SDL_RenderDrawRectsF(BACK(a0), a1, a2); }
//= i32 SDL_RenderFillRectF(i32, ptr) = sdl_SDL_RenderFillRectF
int sdl_SDL_RenderFillRectF(uint32_t a0, void * a1) { return SDL_RenderFillRectF(BACK(a0), a1); }
//= i32 SDL_RenderFillRectsF(i32, ptr, i32) = sdl_SDL_RenderFillRectsF
int sdl_SDL_RenderFillRectsF(uint32_t a0, void * a1, int a2) { return SDL_RenderFillRectsF(BACK(a0), a1, a2); }
//= i32 SDL_RenderCopyF(i32, i32, ptr, ptr) = sdl_SDL_RenderCopyF
int sdl_SDL_RenderCopyF(uint32_t a0, uint32_t a1, void * a2, void * a3) { return SDL_RenderCopyF(BACK(a0), BACK(a1), a2, a3); }
//= i32 SDL_RenderCopyExF(i32, i32, ptr, ptr, double, ptr, i32) = sdl_SDL_RenderCopyExF
int sdl_SDL_RenderCopyExF(uint32_t a0, uint32_t a1, void * a2, void * a3, double a4, void * a5, int a6) { return SDL_RenderCopyExF(BACK(a0), BACK(a1), a2, a3, a4, a5, a6); }
//= i32 SDL_RenderGeometry(i32, i32, ptr, i32, ptr, i32) = sdl_SDL_RenderGeometry
int sdl_SDL_RenderGeometry(uint32_t a0, uint32_t a1, void * a2, int a3, void * a4, int a5) { return SDL_RenderGeometry(BACK(a0), BACK(a1), a2, a3, a4, a5); }
//= i32 SDL_RenderGeometryRaw(i32, i32, ptr, i32, ptr, i32, ptr, i32, i32, ptr, i32, i32) = sdl_SDL_RenderGeometryRaw
int sdl_SDL_RenderGeometryRaw(uint32_t a0, uint32_t a1, void * a2, int a3, void * a4, int a5, void * a6, int a7, int a8, void * a9, int a10, int a11) { return SDL_RenderGeometryRaw(BACK(a0), BACK(a1), a2, a3, a4, a5, a6, a7, a8, a9, a10, a11); }
//= i32 SDL_GetPlatform() = sdl_SDL_GetPlatform
uint32_t sdl_SDL_GetPlatform(void) { return bl_sdl_text(SDL_GetPlatform()); }
//= void SDL_GetVersion(ptr) = sdl_SDL_GetVersion
void sdl_SDL_GetVersion(void * a0) { SDL_GetVersion(a0); }
//= i32 SDL_GetRevision() = sdl_SDL_GetRevision
uint32_t sdl_SDL_GetRevision(void) { return bl_sdl_text(SDL_GetRevision()); }
//= i32 SDL_GetRevisionNumber() => 0
//= i32 SDL_GetCPUCount() = sdl_SDL_GetCPUCount
int sdl_SDL_GetCPUCount(void) { return SDL_GetCPUCount(); }
//= i32 SDL_GetCPUCacheLineSize() = sdl_SDL_GetCPUCacheLineSize
int sdl_SDL_GetCPUCacheLineSize(void) { return SDL_GetCPUCacheLineSize(); }
//= i32 SDL_GetSystemRAM() = sdl_SDL_GetSystemRAM
int sdl_SDL_GetSystemRAM(void) { return SDL_GetSystemRAM(); }
//= i32 SDL_HasRDTSC() = sdl_SDL_HasRDTSC
int sdl_SDL_HasRDTSC(void) { return SDL_HasRDTSC(); }
//= i32 SDL_HasMMX() = sdl_SDL_HasMMX
int sdl_SDL_HasMMX(void) { return SDL_HasMMX(); }
//= i32 SDL_HasSSE() = sdl_SDL_HasSSE
int sdl_SDL_HasSSE(void) { return SDL_HasSSE(); }
//= i32 SDL_HasSSE2() = sdl_SDL_HasSSE2
int sdl_SDL_HasSSE2(void) { return SDL_HasSSE2(); }
//= i32 SDL_HasSSE3() = sdl_SDL_HasSSE3
int sdl_SDL_HasSSE3(void) { return SDL_HasSSE3(); }
//= i32 SDL_HasSSE41() = sdl_SDL_HasSSE41
int sdl_SDL_HasSSE41(void) { return SDL_HasSSE41(); }
//= i32 SDL_HasSSE42() = sdl_SDL_HasSSE42
int sdl_SDL_HasSSE42(void) { return SDL_HasSSE42(); }
//= i32 SDL_HasAVX() = sdl_SDL_HasAVX
int sdl_SDL_HasAVX(void) { return SDL_HasAVX(); }
//= i32 SDL_HasAVX2() = sdl_SDL_HasAVX2
int sdl_SDL_HasAVX2(void) { return SDL_HasAVX2(); }
//= i32 SDL_HasAVX512F() = sdl_SDL_HasAVX512F
int sdl_SDL_HasAVX512F(void) { return SDL_HasAVX512F(); }
//= i32 SDL_Has3DNow() = sdl_SDL_Has3DNow
int sdl_SDL_Has3DNow(void) { return SDL_Has3DNow(); }
//= i32 SDL_HasAltiVec() = sdl_SDL_HasAltiVec
int sdl_SDL_HasAltiVec(void) { return SDL_HasAltiVec(); }
//= i32 SDL_HasNEON() = sdl_SDL_HasNEON
int sdl_SDL_HasNEON(void) { return SDL_HasNEON(); }
//= i32 SDL_GetPowerInfo(ptr, ptr) = sdl_SDL_GetPowerInfo
int sdl_SDL_GetPowerInfo(void * a0, void * a1) { return SDL_GetPowerInfo(a0, a1); }
//= void SDL_LogSetPriority(i32, i32) = sdl_SDL_LogSetPriority
void sdl_SDL_LogSetPriority(int a0, int a1) { SDL_LogSetPriority(a0, a1); }
//= void SDL_LogSetAllPriority(i32) = sdl_SDL_LogSetAllPriority
void sdl_SDL_LogSetAllPriority(int a0) { SDL_LogSetAllPriority(a0); }
//= i32 SDL_LogGetPriority(i32) = sdl_SDL_LogGetPriority
int sdl_SDL_LogGetPriority(int a0) { return SDL_LogGetPriority(a0); }
//= void SDL_LogResetPriorities() = sdl_SDL_LogResetPriorities
void sdl_SDL_LogResetPriorities(void) { SDL_LogResetPriorities(); }
//= i32 SDL_SetHint(ptr, ptr) = sdl_SDL_SetHint
int sdl_SDL_SetHint(void * a0, void * a1) { return SDL_SetHint(a0, a1); }
//= i32 SDL_SetHintWithPriority(ptr, ptr, i32) = sdl_SDL_SetHintWithPriority
int sdl_SDL_SetHintWithPriority(void * a0, void * a1, int a2) { return SDL_SetHintWithPriority(a0, a1, a2); }
//= i32 SDL_GetHint(ptr) = sdl_SDL_GetHint
uint32_t sdl_SDL_GetHint(void * a0) { return bl_sdl_text(SDL_GetHint(a0)); }
//= i32 SDL_GetHintBoolean(ptr, i32) = sdl_SDL_GetHintBoolean
int sdl_SDL_GetHintBoolean(void * a0, int a1) { return SDL_GetHintBoolean(a0, a1); }
//= void SDL_ClearHints() = sdl_SDL_ClearHints
void sdl_SDL_ClearHints(void) { SDL_ClearHints(); }
//= void SDL_ResetAssertionReport() = sdl_SDL_ResetAssertionReport
void sdl_SDL_ResetAssertionReport(void) { SDL_ResetAssertionReport(); }
//= i32 SDL_NumHaptics() = sdl_SDL_NumHaptics
int sdl_SDL_NumHaptics(void) { return SDL_NumHaptics(); }
//= i32 SDL_HapticName(i32) = sdl_SDL_HapticName
uint32_t sdl_SDL_HapticName(int a0) { return bl_sdl_text(SDL_HapticName(a0)); }
//= i32 SDL_HapticOpen(i32) = sdl_SDL_HapticOpen
uint32_t sdl_SDL_HapticOpen(int a0) { return HANDLE(SDL_HapticOpen(a0)); }
//= i32 SDL_HapticOpened(i32) = sdl_SDL_HapticOpened
int sdl_SDL_HapticOpened(int a0) { return SDL_HapticOpened(a0); }
//= i32 SDL_HapticIndex(i32) = sdl_SDL_HapticIndex
int sdl_SDL_HapticIndex(uint32_t a0) { return SDL_HapticIndex(BACK(a0)); }
//= i32 SDL_MouseIsHaptic() = sdl_SDL_MouseIsHaptic
int sdl_SDL_MouseIsHaptic(void) { return SDL_MouseIsHaptic(); }
//= i32 SDL_HapticOpenFromMouse() = sdl_SDL_HapticOpenFromMouse
uint32_t sdl_SDL_HapticOpenFromMouse(void) { return HANDLE(SDL_HapticOpenFromMouse()); }
//= i32 SDL_HapticOpenFromJoystick(i32) = sdl_SDL_HapticOpenFromJoystick
uint32_t sdl_SDL_HapticOpenFromJoystick(uint32_t a0) { return HANDLE(SDL_HapticOpenFromJoystick(BACK(a0))); }
//= void SDL_HapticClose(i32) = sdl_SDL_HapticClose
void sdl_SDL_HapticClose(uint32_t a0) { SDL_HapticClose(BACK(a0)); }
//= i32 SDL_HapticNumEffects(i32) = sdl_SDL_HapticNumEffects
int sdl_SDL_HapticNumEffects(uint32_t a0) { return SDL_HapticNumEffects(BACK(a0)); }
//= i32 SDL_HapticNumEffectsPlaying(i32) = sdl_SDL_HapticNumEffectsPlaying
int sdl_SDL_HapticNumEffectsPlaying(uint32_t a0) { return SDL_HapticNumEffectsPlaying(BACK(a0)); }
//= i32 SDL_HapticQuery(i32) = sdl_SDL_HapticQuery
int sdl_SDL_HapticQuery(uint32_t a0) { return SDL_HapticQuery(BACK(a0)); }
//= i32 SDL_HapticNumAxes(i32) = sdl_SDL_HapticNumAxes
int sdl_SDL_HapticNumAxes(uint32_t a0) { return SDL_HapticNumAxes(BACK(a0)); }
//= i32 SDL_HapticEffectSupported(ptr, ptr) => 0
//= i32 SDL_HapticNewEffect(ptr, ptr) => -1
//= i32 SDL_HapticUpdateEffect(ptr, i32, ptr) => -1
//= i32 SDL_HapticRunEffect(i32, i32, i32) = sdl_SDL_HapticRunEffect
int sdl_SDL_HapticRunEffect(uint32_t a0, int a1, uint32_t a2) { return SDL_HapticRunEffect(BACK(a0), a1, a2); }
//= i32 SDL_HapticStopEffect(i32, i32) = sdl_SDL_HapticStopEffect
int sdl_SDL_HapticStopEffect(uint32_t a0, int a1) { return SDL_HapticStopEffect(BACK(a0), a1); }
//= void SDL_HapticDestroyEffect(i32, i32) = sdl_SDL_HapticDestroyEffect
void sdl_SDL_HapticDestroyEffect(uint32_t a0, int a1) { SDL_HapticDestroyEffect(BACK(a0), a1); }
//= i32 SDL_HapticGetEffectStatus(i32, i32) = sdl_SDL_HapticGetEffectStatus
int sdl_SDL_HapticGetEffectStatus(uint32_t a0, int a1) { return SDL_HapticGetEffectStatus(BACK(a0), a1); }
//= i32 SDL_HapticSetGain(i32, i32) = sdl_SDL_HapticSetGain
int sdl_SDL_HapticSetGain(uint32_t a0, int a1) { return SDL_HapticSetGain(BACK(a0), a1); }
//= i32 SDL_HapticSetAutocenter(i32, i32) = sdl_SDL_HapticSetAutocenter
int sdl_SDL_HapticSetAutocenter(uint32_t a0, int a1) { return SDL_HapticSetAutocenter(BACK(a0), a1); }
//= i32 SDL_HapticPause(i32) = sdl_SDL_HapticPause
int sdl_SDL_HapticPause(uint32_t a0) { return SDL_HapticPause(BACK(a0)); }
//= i32 SDL_HapticUnpause(i32) = sdl_SDL_HapticUnpause
int sdl_SDL_HapticUnpause(uint32_t a0) { return SDL_HapticUnpause(BACK(a0)); }
//= i32 SDL_HapticStopAll(i32) = sdl_SDL_HapticStopAll
int sdl_SDL_HapticStopAll(uint32_t a0) { return SDL_HapticStopAll(BACK(a0)); }
//= i32 SDL_HapticRumbleSupported(i32) = sdl_SDL_HapticRumbleSupported
int sdl_SDL_HapticRumbleSupported(uint32_t a0) { return SDL_HapticRumbleSupported(BACK(a0)); }
//= i32 SDL_HapticRumbleInit(i32) = sdl_SDL_HapticRumbleInit
int sdl_SDL_HapticRumbleInit(uint32_t a0) { return SDL_HapticRumbleInit(BACK(a0)); }
//= i32 SDL_HapticRumblePlay(i32, float, i32) = sdl_SDL_HapticRumblePlay
int sdl_SDL_HapticRumblePlay(uint32_t a0, float a1, uint32_t a2) { return SDL_HapticRumblePlay(BACK(a0), a1, a2); }
//= i32 SDL_HapticRumbleStop(i32) = sdl_SDL_HapticRumbleStop
int sdl_SDL_HapticRumbleStop(uint32_t a0) { return SDL_HapticRumbleStop(BACK(a0)); }
//= q64 SDL_GetTicks64() = sdl_SDL_GetTicks64
int64_t sdl_SDL_GetTicks64(void) { return SDL_GetTicks64(); }
//= i32 SDL_HasARMSIMD() = sdl_SDL_HasARMSIMD
int sdl_SDL_HasARMSIMD(void) { return SDL_HasARMSIMD(); }
//= i32 SDL_HasLSX() = sdl_SDL_HasLSX
int sdl_SDL_HasLSX(void) { return SDL_HasLSX(); }
//= i32 SDL_HasLASX() = sdl_SDL_HasLASX
int sdl_SDL_HasLASX(void) { return SDL_HasLASX(); }
//= i32 SDL_SIMDGetAlignment() = sdl_SDL_SIMDGetAlignment
uint32_t sdl_SDL_SIMDGetAlignment(void) { return SDL_SIMDGetAlignment(); }
//= i32 SDL_OpenURL(ptr) = sdl_SDL_OpenURL
int sdl_SDL_OpenURL(void * a0) { return SDL_OpenURL(a0); }
//= i32 SDL_GetErrorMsg(ptr, i32) = sdl_SDL_GetErrorMsg
uint32_t sdl_SDL_GetErrorMsg(void * a0, int a1) { return bl_sdl_text(SDL_GetErrorMsg(a0, a1)); }
//= i32 SDL_ResetHint(ptr) = sdl_SDL_ResetHint
int sdl_SDL_ResetHint(void * a0) { return SDL_ResetHint(a0); }
//= void SDL_ResetHints() = sdl_SDL_ResetHints
void sdl_SDL_ResetHints(void) { SDL_ResetHints(); }
//= i32 SDL_MasksToPixelFormatEnum(i32, i32, i32, i32, i32) = sdl_SDL_MasksToPixelFormatEnum
uint32_t sdl_SDL_MasksToPixelFormatEnum(int a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4) { return SDL_MasksToPixelFormatEnum(a0, a1, a2, a3, a4); }
//= i32 SDL_PixelFormatEnumToMasks(i32, ptr, ptr, ptr, ptr, ptr) = sdl_SDL_PixelFormatEnumToMasks
int sdl_SDL_PixelFormatEnumToMasks(uint32_t a0, void * a1, void * a2, void * a3, void * a4, void * a5) { return SDL_PixelFormatEnumToMasks(a0, a1, a2, a3, a4, a5); }
//= i32 SDL_GetPixelFormatName(i32) = sdl_SDL_GetPixelFormatName
uint32_t sdl_SDL_GetPixelFormatName(uint32_t a0) { return bl_sdl_text(SDL_GetPixelFormatName(a0)); }
//= i32 SDL_HasIntersection(ptr, ptr) = sdl_SDL_HasIntersection
int sdl_SDL_HasIntersection(void * a0, void * a1) { return SDL_HasIntersection(a0, a1); }
//= i32 SDL_IntersectRect(ptr, ptr, ptr) = sdl_SDL_IntersectRect
int sdl_SDL_IntersectRect(void * a0, void * a1, void * a2) { return SDL_IntersectRect(a0, a1, a2); }
//= void SDL_UnionRect(ptr, ptr, ptr) = sdl_SDL_UnionRect
void sdl_SDL_UnionRect(void * a0, void * a1, void * a2) { SDL_UnionRect(a0, a1, a2); }
//= i32 SDL_EnclosePoints(ptr, i32, ptr, ptr) = sdl_SDL_EnclosePoints
int sdl_SDL_EnclosePoints(void * a0, int a1, void * a2, void * a3) { return SDL_EnclosePoints(a0, a1, a2, a3); }
//= i32 SDL_IntersectRectAndLine(ptr, ptr, ptr, ptr, ptr) = sdl_SDL_IntersectRectAndLine
int sdl_SDL_IntersectRectAndLine(void * a0, void * a1, void * a2, void * a3, void * a4) { return SDL_IntersectRectAndLine(a0, a1, a2, a3, a4); }
//= i32 SDL_ConvertPixels(i32, i32, i32, ptr, i32, i32, ptr, i32) = sdl_SDL_ConvertPixels
int sdl_SDL_ConvertPixels(int a0, int a1, uint32_t a2, void * a3, int a4, uint32_t a5, void * a6, int a7) { return SDL_ConvertPixels(a0, a1, a2, a3, a4, a5, a6, a7); }
//= void SDL_CalculateGammaRamp(float, ptr) = sdl_SDL_CalculateGammaRamp
void sdl_SDL_CalculateGammaRamp(float a0, void * a1) { SDL_CalculateGammaRamp(a0, a1); }
//= i32 SDL_ComposeCustomBlendMode(i32, i32, i32, i32, i32, i32) = sdl_SDL_ComposeCustomBlendMode
int sdl_SDL_ComposeCustomBlendMode(int a0, int a1, int a2, int a3, int a4, int a5) { return SDL_ComposeCustomBlendMode(a0, a1, a2, a3, a4, a5); }
//= i32 SDL_PremultiplyAlpha(i32, i32, i32, ptr, i32, i32, ptr, i32) = sdl_SDL_PremultiplyAlpha
int sdl_SDL_PremultiplyAlpha(int a0, int a1, uint32_t a2, void * a3, int a4, uint32_t a5, void * a6, int a7) { return SDL_PremultiplyAlpha(a0, a1, a2, a3, a4, a5, a6, a7); }
//= i32 SDL_HasIntersectionF(ptr, ptr) = sdl_SDL_HasIntersectionF
int sdl_SDL_HasIntersectionF(void * a0, void * a1) { return SDL_HasIntersectionF(a0, a1); }
//= i32 SDL_IntersectFRect(ptr, ptr, ptr) = sdl_SDL_IntersectFRect
int sdl_SDL_IntersectFRect(void * a0, void * a1, void * a2) { return SDL_IntersectFRect(a0, a1, a2); }
//= void SDL_UnionFRect(ptr, ptr, ptr) = sdl_SDL_UnionFRect
void sdl_SDL_UnionFRect(void * a0, void * a1, void * a2) { SDL_UnionFRect(a0, a1, a2); }
//= i32 SDL_EncloseFPoints(ptr, i32, ptr, ptr) = sdl_SDL_EncloseFPoints
int sdl_SDL_EncloseFPoints(void * a0, int a1, void * a2, void * a3) { return SDL_EncloseFPoints(a0, a1, a2, a3); }
//= i32 SDL_IntersectFRectAndLine(ptr, ptr, ptr, ptr, ptr) = sdl_SDL_IntersectFRectAndLine
int sdl_SDL_IntersectFRectAndLine(void * a0, void * a1, void * a2, void * a3, void * a4) { return SDL_IntersectFRectAndLine(a0, a1, a2, a3, a4); }
//= i32 SDL_VideoInit(ptr) = sdl_SDL_VideoInit
int sdl_SDL_VideoInit(void * a0) { return SDL_VideoInit(a0); }
//= void SDL_VideoQuit() = sdl_SDL_VideoQuit
void sdl_SDL_VideoQuit(void) { SDL_VideoQuit(); }
//= i32 SDL_GetNumVideoDrivers() = sdl_SDL_GetNumVideoDrivers
int sdl_SDL_GetNumVideoDrivers(void) { return SDL_GetNumVideoDrivers(); }
//= i32 SDL_GetVideoDriver(i32) = sdl_SDL_GetVideoDriver
uint32_t sdl_SDL_GetVideoDriver(int a0) { return bl_sdl_text(SDL_GetVideoDriver(a0)); }
//= i32 SDL_GetCurrentVideoDriver() = sdl_SDL_GetCurrentVideoDriver
uint32_t sdl_SDL_GetCurrentVideoDriver(void) { return bl_sdl_text(SDL_GetCurrentVideoDriver()); }
//= i32 SDL_GetNumVideoDisplays() = sdl_SDL_GetNumVideoDisplays
int sdl_SDL_GetNumVideoDisplays(void) { return SDL_GetNumVideoDisplays(); }
//= i32 SDL_GetDisplayName(i32) = sdl_SDL_GetDisplayName
uint32_t sdl_SDL_GetDisplayName(int a0) { return bl_sdl_text(SDL_GetDisplayName(a0)); }
//= i32 SDL_GetDisplayBounds(i32, ptr) = sdl_SDL_GetDisplayBounds
int sdl_SDL_GetDisplayBounds(int a0, void * a1) { return SDL_GetDisplayBounds(a0, a1); }
//= i32 SDL_GetNumDisplayModes(i32) = sdl_SDL_GetNumDisplayModes
int sdl_SDL_GetNumDisplayModes(int a0) { return SDL_GetNumDisplayModes(a0); }
//= i32 SDL_CreateWindow(ptr, i32, i32, i32, i32, i32) = sdl_SDL_CreateWindow
uint32_t sdl_SDL_CreateWindow(void * a0, int a1, int a2, int a3, int a4, uint32_t a5) { return HANDLE(SDL_CreateWindow(a0, a1, a2, a3, a4, a5)); }
//= i32 SDL_CreateWindowFrom(ptr) = sdl_SDL_CreateWindowFrom
uint32_t sdl_SDL_CreateWindowFrom(void * a0) { return HANDLE(SDL_CreateWindowFrom(a0)); }
//= void SDL_DestroyWindow(i32) = sdl_SDL_DestroyWindow
void sdl_SDL_DestroyWindow(uint32_t a0) { SDL_DestroyWindow(BACK(a0)); }
//= i32 SDL_GetWindowFromID(i32) = sdl_SDL_GetWindowFromID
uint32_t sdl_SDL_GetWindowFromID(uint32_t a0) { return HANDLE(SDL_GetWindowFromID(a0)); }
//= i32 SDL_GetWindowID(i32) = sdl_SDL_GetWindowID
uint32_t sdl_SDL_GetWindowID(uint32_t a0) { return SDL_GetWindowID(BACK(a0)); }
//= i32 SDL_GetWindowDisplayIndex(i32) = sdl_SDL_GetWindowDisplayIndex
int sdl_SDL_GetWindowDisplayIndex(uint32_t a0) { return SDL_GetWindowDisplayIndex(BACK(a0)); }
//= i32 SDL_GetWindowPixelFormat(i32) = sdl_SDL_GetWindowPixelFormat
uint32_t sdl_SDL_GetWindowPixelFormat(uint32_t a0) { return SDL_GetWindowPixelFormat(BACK(a0)); }
//= void SDL_SetWindowTitle(i32, ptr) = sdl_SDL_SetWindowTitle
void sdl_SDL_SetWindowTitle(uint32_t a0, void * a1) { SDL_SetWindowTitle(BACK(a0), a1); }
//= i32 SDL_GetWindowTitle(i32) = sdl_SDL_GetWindowTitle
uint32_t sdl_SDL_GetWindowTitle(uint32_t a0) { return bl_sdl_text(SDL_GetWindowTitle(BACK(a0))); }
//= void SDL_SetWindowPosition(i32, i32, i32) = sdl_SDL_SetWindowPosition
void sdl_SDL_SetWindowPosition(uint32_t a0, int a1, int a2) { SDL_SetWindowPosition(BACK(a0), a1, a2); }
//= void SDL_GetWindowPosition(i32, ptr, ptr) = sdl_SDL_GetWindowPosition
void sdl_SDL_GetWindowPosition(uint32_t a0, void * a1, void * a2) { SDL_GetWindowPosition(BACK(a0), a1, a2); }
//= void SDL_SetWindowSize(i32, i32, i32) = sdl_SDL_SetWindowSize
void sdl_SDL_SetWindowSize(uint32_t a0, int a1, int a2) { SDL_SetWindowSize(BACK(a0), a1, a2); }
//= void SDL_GetWindowSize(i32, ptr, ptr) = sdl_SDL_GetWindowSize
void sdl_SDL_GetWindowSize(uint32_t a0, void * a1, void * a2) { SDL_GetWindowSize(BACK(a0), a1, a2); }
//= void SDL_SetWindowMinimumSize(i32, i32, i32) = sdl_SDL_SetWindowMinimumSize
void sdl_SDL_SetWindowMinimumSize(uint32_t a0, int a1, int a2) { SDL_SetWindowMinimumSize(BACK(a0), a1, a2); }
//= void SDL_SetWindowMaximumSize(i32, i32, i32) = sdl_SDL_SetWindowMaximumSize
void sdl_SDL_SetWindowMaximumSize(uint32_t a0, int a1, int a2) { SDL_SetWindowMaximumSize(BACK(a0), a1, a2); }
//= void SDL_GetWindowMinimumSize(i32, ptr, ptr) = sdl_SDL_GetWindowMinimumSize
void sdl_SDL_GetWindowMinimumSize(uint32_t a0, void * a1, void * a2) { SDL_GetWindowMinimumSize(BACK(a0), a1, a2); }
//= void SDL_GetWindowMaximumSize(i32, ptr, ptr) = sdl_SDL_GetWindowMaximumSize
void sdl_SDL_GetWindowMaximumSize(uint32_t a0, void * a1, void * a2) { SDL_GetWindowMaximumSize(BACK(a0), a1, a2); }
//= i32 SDL_GetWindowFlags(i32) = sdl_SDL_GetWindowFlags
uint32_t sdl_SDL_GetWindowFlags(uint32_t a0) { return SDL_GetWindowFlags(BACK(a0)); }
//= void SDL_ShowWindow(i32) = sdl_SDL_ShowWindow
void sdl_SDL_ShowWindow(uint32_t a0) { SDL_ShowWindow(BACK(a0)); }
//= void SDL_HideWindow(i32) = sdl_SDL_HideWindow
void sdl_SDL_HideWindow(uint32_t a0) { SDL_HideWindow(BACK(a0)); }
//= void SDL_RaiseWindow(i32) = sdl_SDL_RaiseWindow
void sdl_SDL_RaiseWindow(uint32_t a0) { SDL_RaiseWindow(BACK(a0)); }
//= void SDL_MaximizeWindow(i32) = sdl_SDL_MaximizeWindow
void sdl_SDL_MaximizeWindow(uint32_t a0) { SDL_MaximizeWindow(BACK(a0)); }
//= void SDL_MinimizeWindow(i32) = sdl_SDL_MinimizeWindow
void sdl_SDL_MinimizeWindow(uint32_t a0) { SDL_MinimizeWindow(BACK(a0)); }
//= void SDL_RestoreWindow(i32) = sdl_SDL_RestoreWindow
void sdl_SDL_RestoreWindow(uint32_t a0) { SDL_RestoreWindow(BACK(a0)); }
//= void SDL_SetWindowBordered(i32, i32) = sdl_SDL_SetWindowBordered
void sdl_SDL_SetWindowBordered(uint32_t a0, int a1) { SDL_SetWindowBordered(BACK(a0), a1); }
//= i32 SDL_SetWindowFullscreen(i32, i32) = sdl_SDL_SetWindowFullscreen
int sdl_SDL_SetWindowFullscreen(uint32_t a0, uint32_t a1) { return SDL_SetWindowFullscreen(BACK(a0), a1); }
//= void SDL_SetWindowGrab(i32, i32) = sdl_SDL_SetWindowGrab
void sdl_SDL_SetWindowGrab(uint32_t a0, int a1) { SDL_SetWindowGrab(BACK(a0), a1); }
//= i32 SDL_GetWindowGrab(i32) = sdl_SDL_GetWindowGrab
int sdl_SDL_GetWindowGrab(uint32_t a0) { return SDL_GetWindowGrab(BACK(a0)); }
//= i32 SDL_GetGrabbedWindow() = sdl_SDL_GetGrabbedWindow
uint32_t sdl_SDL_GetGrabbedWindow(void) { return HANDLE(SDL_GetGrabbedWindow()); }
//= i32 SDL_GetKeyboardFocus() = sdl_SDL_GetKeyboardFocus
uint32_t sdl_SDL_GetKeyboardFocus(void) { return HANDLE(SDL_GetKeyboardFocus()); }
//= i32 SDL_GetMouseFocus() = sdl_SDL_GetMouseFocus
uint32_t sdl_SDL_GetMouseFocus(void) { return HANDLE(SDL_GetMouseFocus()); }
//= i32 SDL_CreateShapedWindow(ptr, i32, i32, i32, i32, i32) = sdl_SDL_CreateShapedWindow
uint32_t sdl_SDL_CreateShapedWindow(void * a0, int a1, int a2, int a3, int a4, uint32_t a5) { return HANDLE(SDL_CreateShapedWindow(a0, a1, a2, a3, a4, a5)); }
//= i32 SDL_IsShapedWindow(i32) = sdl_SDL_IsShapedWindow
int sdl_SDL_IsShapedWindow(uint32_t a0) { return SDL_IsShapedWindow(BACK(a0)); }
//= i32 SDL_SetWindowGammaRamp(i32, ptr, ptr, ptr) = sdl_SDL_SetWindowGammaRamp
int sdl_SDL_SetWindowGammaRamp(uint32_t a0, void * a1, void * a2, void * a3) { return SDL_SetWindowGammaRamp(BACK(a0), a1, a2, a3); }
//= i32 SDL_GetWindowGammaRamp(i32, ptr, ptr, ptr) = sdl_SDL_GetWindowGammaRamp
int sdl_SDL_GetWindowGammaRamp(uint32_t a0, void * a1, void * a2, void * a3) { return SDL_GetWindowGammaRamp(BACK(a0), a1, a2, a3); }
//= i32 SDL_SetWindowBrightness(i32, float) = sdl_SDL_SetWindowBrightness
int sdl_SDL_SetWindowBrightness(uint32_t a0, float a1) { return SDL_SetWindowBrightness(BACK(a0), a1); }
//= float SDL_GetWindowBrightness(i32) = sdl_SDL_GetWindowBrightness
float sdl_SDL_GetWindowBrightness(uint32_t a0) { return SDL_GetWindowBrightness(BACK(a0)); }
//= void SDL_EnableScreenSaver() = sdl_SDL_EnableScreenSaver
void sdl_SDL_EnableScreenSaver(void) { SDL_EnableScreenSaver(); }
//= void SDL_DisableScreenSaver() = sdl_SDL_DisableScreenSaver
void sdl_SDL_DisableScreenSaver(void) { SDL_DisableScreenSaver(); }
//= i32 SDL_IsScreenSaverEnabled() = sdl_SDL_IsScreenSaverEnabled
int sdl_SDL_IsScreenSaverEnabled(void) { return SDL_IsScreenSaverEnabled(); }
//= i32 SDL_CreateCursor(ptr, ptr, i32, i32, i32, i32) = sdl_SDL_CreateCursor
uint32_t sdl_SDL_CreateCursor(void * a0, void * a1, int a2, int a3, int a4, int a5) { return HANDLE(SDL_CreateCursor(a0, a1, a2, a3, a4, a5)); }
//= i32 SDL_CreateSystemCursor(i32) = sdl_SDL_CreateSystemCursor
uint32_t sdl_SDL_CreateSystemCursor(int a0) { return HANDLE(SDL_CreateSystemCursor(a0)); }
//= i32 SDL_GetDefaultCursor() = sdl_SDL_GetDefaultCursor
uint32_t sdl_SDL_GetDefaultCursor(void) { return HANDLE(SDL_GetDefaultCursor()); }
//= i32 SDL_GetCursor() = sdl_SDL_GetCursor
uint32_t sdl_SDL_GetCursor(void) { return HANDLE(SDL_GetCursor()); }
//= void SDL_SetCursor(i32) = sdl_SDL_SetCursor
void sdl_SDL_SetCursor(uint32_t a0) { SDL_SetCursor(BACK(a0)); }
//= void SDL_FreeCursor(i32) = sdl_SDL_FreeCursor
void sdl_SDL_FreeCursor(uint32_t a0) { SDL_FreeCursor(BACK(a0)); }
//= i32 SDL_SetClipboardText(ptr) = sdl_SDL_SetClipboardText
int sdl_SDL_SetClipboardText(void * a0) { return SDL_SetClipboardText(a0); }
//= i32 SDL_HasClipboardText() = sdl_SDL_HasClipboardText
int sdl_SDL_HasClipboardText(void) { return SDL_HasClipboardText(); }
//= i32 SDL_GL_LoadLibrary(ptr) = sdl_SDL_GL_LoadLibrary
int sdl_SDL_GL_LoadLibrary(void * a0) { return SDL_GL_LoadLibrary(a0); }
//= void SDL_GL_UnloadLibrary() = sdl_SDL_GL_UnloadLibrary
void sdl_SDL_GL_UnloadLibrary(void) { SDL_GL_UnloadLibrary(); }
//= i32 SDL_GL_ExtensionSupported(ptr) = sdl_SDL_GL_ExtensionSupported
int sdl_SDL_GL_ExtensionSupported(void * a0) { return SDL_GL_ExtensionSupported(a0); }
//= i32 SDL_GL_SetAttribute(i32, i32) = sdl_SDL_GL_SetAttribute
int sdl_SDL_GL_SetAttribute(int a0, int a1) { return SDL_GL_SetAttribute(a0, a1); }
//= i32 SDL_GL_GetAttribute(i32, ptr) = sdl_SDL_GL_GetAttribute
int sdl_SDL_GL_GetAttribute(int a0, void * a1) { return SDL_GL_GetAttribute(a0, a1); }
//= void SDL_GL_ResetAttributes() = sdl_SDL_GL_ResetAttributes
void sdl_SDL_GL_ResetAttributes(void) { SDL_GL_ResetAttributes(); }
//= i32 SDL_GL_GetCurrentWindow() = sdl_SDL_GL_GetCurrentWindow
uint32_t sdl_SDL_GL_GetCurrentWindow(void) { return HANDLE(SDL_GL_GetCurrentWindow()); }
//= void SDL_GL_GetDrawableSize(i32, ptr, ptr) = sdl_SDL_GL_GetDrawableSize
void sdl_SDL_GL_GetDrawableSize(uint32_t a0, void * a1, void * a2) { SDL_GL_GetDrawableSize(BACK(a0), a1, a2); }
//= i32 SDL_GL_SetSwapInterval(i32) = sdl_SDL_GL_SetSwapInterval
int sdl_SDL_GL_SetSwapInterval(int a0) { return SDL_GL_SetSwapInterval(a0); }
//= i32 SDL_GL_GetSwapInterval() = sdl_SDL_GL_GetSwapInterval
int sdl_SDL_GL_GetSwapInterval(void) { return SDL_GL_GetSwapInterval(); }
//= void SDL_GL_SwapWindow(i32) = sdl_SDL_GL_SwapWindow
void sdl_SDL_GL_SwapWindow(uint32_t a0) { SDL_GL_SwapWindow(BACK(a0)); }
//= i32 SDL_Direct3D9GetAdapterIndex(i32) => -1
//= i32 SDL_DXGIGetOutputInfo(i32, ptr, ptr) => 0
//= i32 SDL_RegisterApp(ptr, i32, ptr) => -1
//= void SDL_UnregisterApp() => 0
//= i32 SDL_GetDisplayDPI(i32, ptr, ptr, ptr) = sdl_SDL_GetDisplayDPI
int sdl_SDL_GetDisplayDPI(int a0, void * a1, void * a2, void * a3) { return SDL_GetDisplayDPI(a0, a1, a2, a3); }
//= i32 SDL_GetDisplayUsableBounds(i32, ptr) = sdl_SDL_GetDisplayUsableBounds
int sdl_SDL_GetDisplayUsableBounds(int a0, void * a1) { return SDL_GetDisplayUsableBounds(a0, a1); }
//= i32 SDL_GetDisplayOrientation(i32) = sdl_SDL_GetDisplayOrientation
int sdl_SDL_GetDisplayOrientation(int a0) { return SDL_GetDisplayOrientation(a0); }
//= i32 SDL_GetPointDisplayIndex(ptr) = sdl_SDL_GetPointDisplayIndex
int sdl_SDL_GetPointDisplayIndex(void * a0) { return SDL_GetPointDisplayIndex(a0); }
//= i32 SDL_GetRectDisplayIndex(ptr) = sdl_SDL_GetRectDisplayIndex
int sdl_SDL_GetRectDisplayIndex(void * a0) { return SDL_GetRectDisplayIndex(a0); }
//= i32 SDL_IsTablet() = sdl_SDL_IsTablet
int sdl_SDL_IsTablet(void) { return SDL_IsTablet(); }
//= i32 SDL_GetWindowBordersSize(i32, ptr, ptr, ptr, ptr) = sdl_SDL_GetWindowBordersSize
int sdl_SDL_GetWindowBordersSize(uint32_t a0, void * a1, void * a2, void * a3, void * a4) { return SDL_GetWindowBordersSize(BACK(a0), a1, a2, a3, a4); }
//= i32 SDL_SetWindowOpacity(i32, float) = sdl_SDL_SetWindowOpacity
int sdl_SDL_SetWindowOpacity(uint32_t a0, float a1) { return SDL_SetWindowOpacity(BACK(a0), a1); }
//= i32 SDL_GetWindowOpacity(i32, ptr) = sdl_SDL_GetWindowOpacity
int sdl_SDL_GetWindowOpacity(uint32_t a0, void * a1) { return SDL_GetWindowOpacity(BACK(a0), a1); }
//= i32 SDL_SetWindowInputFocus(i32) = sdl_SDL_SetWindowInputFocus
int sdl_SDL_SetWindowInputFocus(uint32_t a0) { return SDL_SetWindowInputFocus(BACK(a0)); }
//= i32 SDL_SetWindowModalFor(i32, i32) = sdl_SDL_SetWindowModalFor
int sdl_SDL_SetWindowModalFor(uint32_t a0, uint32_t a1) { return SDL_SetWindowModalFor(BACK(a0), BACK(a1)); }
//= i32 SDL_FlashWindow(i32, i32) = sdl_SDL_FlashWindow
int sdl_SDL_FlashWindow(uint32_t a0, int a1) { return SDL_FlashWindow(BACK(a0), a1); }
//= void SDL_SetWindowResizable(i32, i32) = sdl_SDL_SetWindowResizable
void sdl_SDL_SetWindowResizable(uint32_t a0, int a1) { SDL_SetWindowResizable(BACK(a0), a1); }
//= void SDL_SetWindowAlwaysOnTop(i32, i32) = sdl_SDL_SetWindowAlwaysOnTop
void sdl_SDL_SetWindowAlwaysOnTop(uint32_t a0, int a1) { SDL_SetWindowAlwaysOnTop(BACK(a0), a1); }
//= void SDL_SetWindowKeyboardGrab(i32, i32) = sdl_SDL_SetWindowKeyboardGrab
void sdl_SDL_SetWindowKeyboardGrab(uint32_t a0, int a1) { SDL_SetWindowKeyboardGrab(BACK(a0), a1); }
//= i32 SDL_GetWindowKeyboardGrab(i32) = sdl_SDL_GetWindowKeyboardGrab
int sdl_SDL_GetWindowKeyboardGrab(uint32_t a0) { return SDL_GetWindowKeyboardGrab(BACK(a0)); }
//= void SDL_SetWindowMouseGrab(i32, i32) = sdl_SDL_SetWindowMouseGrab
void sdl_SDL_SetWindowMouseGrab(uint32_t a0, int a1) { SDL_SetWindowMouseGrab(BACK(a0), a1); }
//= i32 SDL_GetWindowMouseGrab(i32) = sdl_SDL_GetWindowMouseGrab
int sdl_SDL_GetWindowMouseGrab(uint32_t a0) { return SDL_GetWindowMouseGrab(BACK(a0)); }
//= i32 SDL_SetWindowMouseRect(i32, ptr) = sdl_SDL_SetWindowMouseRect
int sdl_SDL_SetWindowMouseRect(uint32_t a0, void * a1) { return SDL_SetWindowMouseRect(BACK(a0), a1); }
//= void SDL_GetWindowSizeInPixels(i32, ptr, ptr) = sdl_SDL_GetWindowSizeInPixels
void sdl_SDL_GetWindowSizeInPixels(uint32_t a0, void * a1, void * a2) { SDL_GetWindowSizeInPixels(BACK(a0), a1, a2); }
//= i32 SDL_HasWindowSurface(i32) = sdl_SDL_HasWindowSurface
int sdl_SDL_HasWindowSurface(uint32_t a0) { return SDL_HasWindowSurface(BACK(a0)); }
//= i32 SDL_DestroyWindowSurface(i32) = sdl_SDL_DestroyWindowSurface
int sdl_SDL_DestroyWindowSurface(uint32_t a0) { return SDL_DestroyWindowSurface(BACK(a0)); }
//= i32 SDL_Vulkan_LoadLibrary(ptr) => -1
//= void SDL_Vulkan_UnloadLibrary() => 0
//= void SDL_Vulkan_GetDrawableSize(ptr, ptr, ptr) => 0
//= void SDL_Metal_GetDrawableSize(i32, ptr, ptr) = sdl_SDL_Metal_GetDrawableSize
void sdl_SDL_Metal_GetDrawableSize(uint32_t a0, void * a1, void * a2) { SDL_Metal_GetDrawableSize(BACK(a0), a1, a2); }
//= i32 SDL_SetPrimarySelectionText(ptr) = sdl_SDL_SetPrimarySelectionText
int sdl_SDL_SetPrimarySelectionText(void * a0) { return SDL_SetPrimarySelectionText(a0); }
//= i32 SDL_HasPrimarySelectionText() = sdl_SDL_HasPrimarySelectionText
int sdl_SDL_HasPrimarySelectionText(void) { return SDL_HasPrimarySelectionText(); }
//= i32 SDL_Init(i32) = sdl_SDL_Init
int sdl_SDL_Init(uint32_t a0) { return SDL_Init(a0); }
//= i32 SDL_InitSubSystem(i32) = sdl_SDL_InitSubSystem
int sdl_SDL_InitSubSystem(uint32_t a0) { return SDL_InitSubSystem(a0); }
//= i32 SDL_WasInit(i32) = sdl_SDL_WasInit
uint32_t sdl_SDL_WasInit(uint32_t a0) { return SDL_WasInit(a0); }
//= void SDL_QuitSubSystem(i32) = sdl_SDL_QuitSubSystem
void sdl_SDL_QuitSubSystem(uint32_t a0) { SDL_QuitSubSystem(a0); }
//= void SDL_Quit() = sdl_SDL_Quit
void sdl_SDL_Quit(void) { SDL_Quit(); }
//= void SDL_SetMainReady() = sdl_SDL_SetMainReady
void sdl_SDL_SetMainReady(void) { SDL_SetMainReady(); }
//= i32 SDL_GetError() = sdl_SDL_GetError
uint32_t sdl_SDL_GetError(void) { return bl_sdl_text(SDL_GetError()); }
//= void SDL_ClearError() = sdl_SDL_ClearError
void sdl_SDL_ClearError(void) { SDL_ClearError(); }
//= i32 SDL_Error(i32) = sdl_SDL_Error
int sdl_SDL_Error(int a0) { return SDL_Error(a0); }
//= i32 SDL_GetTicks() = sdl_SDL_GetTicks
uint32_t sdl_SDL_GetTicks(void) { return SDL_GetTicks(); }
//= q64 SDL_GetPerformanceCounter() = sdl_SDL_GetPerformanceCounter
int64_t sdl_SDL_GetPerformanceCounter(void) { return SDL_GetPerformanceCounter(); }
//= q64 SDL_GetPerformanceFrequency() = sdl_SDL_GetPerformanceFrequency
int64_t sdl_SDL_GetPerformanceFrequency(void) { return SDL_GetPerformanceFrequency(); }
//= void SDL_Delay(i32) = x_Sleep
//= i32 SDL_ShowSimpleMessageBox(i32, ptr, ptr, i32) = sdl_SDL_ShowSimpleMessageBox
int sdl_SDL_ShowSimpleMessageBox(uint32_t a0, void * a1, void * a2, uint32_t a3) { return SDL_ShowSimpleMessageBox(a0, a1, a2, BACK(a3)); }
//= i32 SDL_strcmp(ptr, ptr) = sdl_SDL_strcmp
int sdl_SDL_strcmp(void * a0, void * a1) { return SDL_strcmp(a0, a1); }
//= i32 SDL_isspace(i32) = sdl_SDL_isspace
int sdl_SDL_isspace(int a0) { return SDL_isspace(a0); }
//= i32 SDL_memcmp(ptr, ptr, i32) = sdl_SDL_memcmp
int sdl_SDL_memcmp(void * a0, void * a1, uint32_t a2) { return SDL_memcmp(a0, a1, a2); }
//= i32 SDL_abs(i32) = sdl_SDL_abs
int sdl_SDL_abs(int a0) { return SDL_abs(a0); }
//= i32 SDL_isdigit(i32) = sdl_SDL_isdigit
int sdl_SDL_isdigit(int a0) { return SDL_isdigit(a0); }
//= i32 SDL_toupper(i32) = sdl_SDL_toupper
int sdl_SDL_toupper(int a0) { return SDL_toupper(a0); }
//= i32 SDL_tolower(i32) = sdl_SDL_tolower
int sdl_SDL_tolower(int a0) { return SDL_tolower(a0); }
//= i32 SDL_strlen(ptr) = sdl_SDL_strlen
uint32_t sdl_SDL_strlen(void * a0) { return SDL_strlen(a0); }
//= i32 SDL_strrev(ptr) = sdl_SDL_strrev
uint32_t sdl_SDL_strrev(void * a0) { return bl_sdl_text(SDL_strrev(a0)); }
//= i32 SDL_strupr(ptr) = sdl_SDL_strupr
uint32_t sdl_SDL_strupr(void * a0) { return bl_sdl_text(SDL_strupr(a0)); }
//= i32 SDL_strlwr(ptr) = sdl_SDL_strlwr
uint32_t sdl_SDL_strlwr(void * a0) { return bl_sdl_text(SDL_strlwr(a0)); }
//= i32 SDL_strchr(ptr, i32) = sdl_SDL_strchr
uint32_t sdl_SDL_strchr(void * a0, int a1) { return bl_sdl_text(SDL_strchr(a0, a1)); }
//= i32 SDL_strrchr(ptr, i32) = sdl_SDL_strrchr
uint32_t sdl_SDL_strrchr(void * a0, int a1) { return bl_sdl_text(SDL_strrchr(a0, a1)); }
//= i32 SDL_strstr(ptr, ptr) = sdl_SDL_strstr
uint32_t sdl_SDL_strstr(void * a0, void * a1) { return bl_sdl_text(SDL_strstr(a0, a1)); }
//= i32 SDL_strncmp(ptr, ptr, i32) = sdl_SDL_strncmp
int sdl_SDL_strncmp(void * a0, void * a1, uint32_t a2) { return SDL_strncmp(a0, a1, a2); }
//= i32 SDL_strcasecmp(ptr, ptr) = sdl_SDL_strcasecmp
int sdl_SDL_strcasecmp(void * a0, void * a1) { return SDL_strcasecmp(a0, a1); }
//= i32 SDL_strncasecmp(ptr, ptr, i32) = sdl_SDL_strncasecmp
int sdl_SDL_strncasecmp(void * a0, void * a1, uint32_t a2) { return SDL_strncasecmp(a0, a1, a2); }
//= i32 SDL_itoa(i32, ptr, i32) = sdl_SDL_itoa
uint32_t sdl_SDL_itoa(int a0, void * a1, int a2) { return bl_sdl_text(SDL_itoa(a0, a1, a2)); }
//= i32 SDL_ltoa(i32, ptr, i32) = sdl_SDL_ltoa
uint32_t sdl_SDL_ltoa(int a0, void * a1, int a2) { return bl_sdl_text(SDL_ltoa(a0, a1, a2)); }
//= i32 SDL_uitoa(i32, ptr, i32) = sdl_SDL_uitoa
uint32_t sdl_SDL_uitoa(int a0, void * a1, int a2) { return bl_sdl_text(SDL_uitoa(a0, a1, a2)); }
//= i32 SDL_ultoa(i32, ptr, i32) = sdl_SDL_ultoa
uint32_t sdl_SDL_ultoa(uint32_t a0, void * a1, int a2) { return bl_sdl_text(SDL_ultoa(a0, a1, a2)); }
//= i32 SDL_lltoa(q64, ptr, i32) = sdl_SDL_lltoa
uint32_t sdl_SDL_lltoa(int64_t a0, void * a1, int a2) { return bl_sdl_text(SDL_lltoa(a0, a1, a2)); }
//= i32 SDL_ulltoa(q64, ptr, i32) = sdl_SDL_ulltoa
uint32_t sdl_SDL_ulltoa(int64_t a0, void * a1, int a2) { return bl_sdl_text(SDL_ulltoa(a0, a1, a2)); }
//= i32 SDL_atoi(ptr) = sdl_SDL_atoi
int sdl_SDL_atoi(void * a0) { return SDL_atoi(a0); }
//= double SDL_atof(ptr) = sdl_SDL_atof
double sdl_SDL_atof(void * a0) { return SDL_atof(a0); }
//= double SDL_acos(double) = sdl_SDL_acos
double sdl_SDL_acos(double a0) { return SDL_acos(a0); }
//= double SDL_asin(double) = sdl_SDL_asin
double sdl_SDL_asin(double a0) { return SDL_asin(a0); }
//= double SDL_atan(double) = sdl_SDL_atan
double sdl_SDL_atan(double a0) { return SDL_atan(a0); }
//= double SDL_ceil(double) = sdl_SDL_ceil
double sdl_SDL_ceil(double a0) { return SDL_ceil(a0); }
//= double SDL_cos(double) = sdl_SDL_cos
double sdl_SDL_cos(double a0) { return SDL_cos(a0); }
//= float SDL_cosf(float) = sdl_SDL_cosf
float sdl_SDL_cosf(float a0) { return SDL_cosf(a0); }
//= double SDL_fabs(double) = sdl_SDL_fabs
double sdl_SDL_fabs(double a0) { return SDL_fabs(a0); }
//= double SDL_floor(double) = sdl_SDL_floor
double sdl_SDL_floor(double a0) { return SDL_floor(a0); }
//= double SDL_log(double) = sdl_SDL_log
double sdl_SDL_log(double a0) { return SDL_log(a0); }
//= double SDL_sin(double) = sdl_SDL_sin
double sdl_SDL_sin(double a0) { return SDL_sin(a0); }
//= float SDL_sinf(float) = sdl_SDL_sinf
float sdl_SDL_sinf(float a0) { return SDL_sinf(a0); }
//= double SDL_sqrt(double) = sdl_SDL_sqrt
double sdl_SDL_sqrt(double a0) { return SDL_sqrt(a0); }
//= float SDL_sqrtf(float) = sdl_SDL_sqrtf
float sdl_SDL_sqrtf(float a0) { return SDL_sqrtf(a0); }
//= double SDL_tan(double) = sdl_SDL_tan
double sdl_SDL_tan(double a0) { return SDL_tan(a0); }
//= float SDL_tanf(float) = sdl_SDL_tanf
float sdl_SDL_tanf(float a0) { return SDL_tanf(a0); }
//= double SDL_atan2(double, double) = sdl_SDL_atan2
double sdl_SDL_atan2(double a0, double a1) { return SDL_atan2(a0, a1); }
//= double SDL_pow(double, double) = sdl_SDL_pow
double sdl_SDL_pow(double a0, double a1) { return SDL_pow(a0, a1); }
//= double SDL_copysign(double, double) = sdl_SDL_copysign
double sdl_SDL_copysign(double a0, double a1) { return SDL_copysign(a0, a1); }
//= double SDL_scalbn(double, i32) = sdl_SDL_scalbn
double sdl_SDL_scalbn(double a0, int a1) { return SDL_scalbn(a0, a1); }
//= i32 SDL_getenv(ptr) = sdl_SDL_getenv
uint32_t sdl_SDL_getenv(void * a0) { return bl_sdl_text(SDL_getenv(a0)); }
//= i32 SDL_setenv(ptr, ptr, i32) = sdl_SDL_setenv
int sdl_SDL_setenv(void * a0, void * a1, int a2) { return SDL_setenv(a0, a1, a2); }
//= float SDL_acosf(float) = sdl_SDL_acosf
float sdl_SDL_acosf(float a0) { return SDL_acosf(a0); }
//= float SDL_asinf(float) = sdl_SDL_asinf
float sdl_SDL_asinf(float a0) { return SDL_asinf(a0); }
//= float SDL_atanf(float) = sdl_SDL_atanf
float sdl_SDL_atanf(float a0) { return SDL_atanf(a0); }
//= float SDL_ceilf(float) = sdl_SDL_ceilf
float sdl_SDL_ceilf(float a0) { return SDL_ceilf(a0); }
//= float SDL_fabsf(float) = sdl_SDL_fabsf
float sdl_SDL_fabsf(float a0) { return SDL_fabsf(a0); }
//= float SDL_floorf(float) = sdl_SDL_floorf
float sdl_SDL_floorf(float a0) { return SDL_floorf(a0); }
//= float SDL_logf(float) = sdl_SDL_logf
float sdl_SDL_logf(float a0) { return SDL_logf(a0); }
//= double SDL_log10(double) = sdl_SDL_log10
double sdl_SDL_log10(double a0) { return SDL_log10(a0); }
//= float SDL_log10f(float) = sdl_SDL_log10f
float sdl_SDL_log10f(float a0) { return SDL_log10f(a0); }
//= double SDL_exp(double) = sdl_SDL_exp
double sdl_SDL_exp(double a0) { return SDL_exp(a0); }
//= float SDL_expf(float) = sdl_SDL_expf
float sdl_SDL_expf(float a0) { return SDL_expf(a0); }
//= double SDL_trunc(double) = sdl_SDL_trunc
double sdl_SDL_trunc(double a0) { return SDL_trunc(a0); }
//= float SDL_truncf(float) = sdl_SDL_truncf
float sdl_SDL_truncf(float a0) { return SDL_truncf(a0); }
//= double SDL_round(double) = sdl_SDL_round
double sdl_SDL_round(double a0) { return SDL_round(a0); }
//= float SDL_roundf(float) = sdl_SDL_roundf
float sdl_SDL_roundf(float a0) { return SDL_roundf(a0); }
//= i32 SDL_lround(double) = sdl_SDL_lround
int sdl_SDL_lround(double a0) { return SDL_lround(a0); }
//= i32 SDL_lroundf(float) = sdl_SDL_lroundf
int sdl_SDL_lroundf(float a0) { return SDL_lroundf(a0); }
//= float SDL_atan2f(float, float) = sdl_SDL_atan2f
float sdl_SDL_atan2f(float a0, float a1) { return SDL_atan2f(a0, a1); }
//= float SDL_powf(float, float) = sdl_SDL_powf
float sdl_SDL_powf(float a0, float a1) { return SDL_powf(a0, a1); }
//= float SDL_copysignf(float, float) = sdl_SDL_copysignf
float sdl_SDL_copysignf(float a0, float a1) { return SDL_copysignf(a0, a1); }
//= double SDL_fmod(double, double) = sdl_SDL_fmod
double sdl_SDL_fmod(double a0, double a1) { return SDL_fmod(a0, a1); }
//= float SDL_fmodf(float, float) = sdl_SDL_fmodf
float sdl_SDL_fmodf(float a0, float a1) { return SDL_fmodf(a0, a1); }
//= float SDL_scalbnf(float, i32) = sdl_SDL_scalbnf
float sdl_SDL_scalbnf(float a0, int a1) { return SDL_scalbnf(a0, a1); }
//= i32 SDL_isalpha(i32) = sdl_SDL_isalpha
int sdl_SDL_isalpha(int a0) { return SDL_isalpha(a0); }
//= i32 SDL_isalnum(i32) = sdl_SDL_isalnum
int sdl_SDL_isalnum(int a0) { return SDL_isalnum(a0); }
//= i32 SDL_isblank(i32) = sdl_SDL_isblank
int sdl_SDL_isblank(int a0) { return SDL_isblank(a0); }
//= i32 SDL_iscntrl(i32) = sdl_SDL_iscntrl
int sdl_SDL_iscntrl(int a0) { return SDL_iscntrl(a0); }
//= i32 SDL_isxdigit(i32) = sdl_SDL_isxdigit
int sdl_SDL_isxdigit(int a0) { return SDL_isxdigit(a0); }
//= i32 SDL_ispunct(i32) = sdl_SDL_ispunct
int sdl_SDL_ispunct(int a0) { return SDL_ispunct(a0); }
//= i32 SDL_isprint(i32) = sdl_SDL_isprint
int sdl_SDL_isprint(int a0) { return SDL_isprint(a0); }
//= i32 SDL_isgraph(i32) = sdl_SDL_isgraph
int sdl_SDL_isgraph(int a0) { return SDL_isgraph(a0); }
//= i32 SDL_isupper(i32) = sdl_SDL_isupper
int sdl_SDL_isupper(int a0) { return SDL_isupper(a0); }
//= i32 SDL_islower(i32) = sdl_SDL_islower
int sdl_SDL_islower(int a0) { return SDL_islower(a0); }
//= i32 SDL_utf8strlen(ptr) = sdl_SDL_utf8strlen
uint32_t sdl_SDL_utf8strlen(void * a0) { return SDL_utf8strlen(a0); }
//= i32 SDL_utf8strnlen(ptr, i32) = sdl_SDL_utf8strnlen
uint32_t sdl_SDL_utf8strnlen(void * a0, uint32_t a1) { return SDL_utf8strnlen(a0, a1); }
//= i32 SDL_strcasestr(ptr, ptr) = sdl_SDL_strcasestr
uint32_t sdl_SDL_strcasestr(void * a0, void * a1) { return bl_sdl_text(SDL_strcasestr(a0, a1)); }
//= i32 SDL_crc32(i32, ptr, i32) = sdl_SDL_crc32
uint32_t sdl_SDL_crc32(uint32_t a0, void * a1, uint32_t a2) { return SDL_crc32(a0, a1, a2); }
//= i16 SDL_crc16(i16, ptr, i32) = sdl_SDL_crc16
uint16_t sdl_SDL_crc16(uint16_t a0, void * a1, uint32_t a2) { return SDL_crc16(a0, a1, a2); }
//= i32 SDL_GetNumAllocations() = sdl_SDL_GetNumAllocations
int sdl_SDL_GetNumAllocations(void) { return SDL_GetNumAllocations(); }
//= i32 SDL_GetAudioDeviceStatus(i32) = sdl_SDL_GetAudioDeviceStatus
int sdl_SDL_GetAudioDeviceStatus(int a0) { return SDL_GetAudioDeviceStatus(a0); }
//= i32 SDL_GetAudioStatus() = sdl_SDL_GetAudioStatus
int sdl_SDL_GetAudioStatus(void) { return SDL_GetAudioStatus(); }
//= void SDL_UnlockAudio() = sdl_SDL_UnlockAudio
void sdl_SDL_UnlockAudio(void) { SDL_UnlockAudio(); }
//= void SDL_UnlockAudioDevice(i32) = sdl_SDL_UnlockAudioDevice
void sdl_SDL_UnlockAudioDevice(int a0) { SDL_UnlockAudioDevice(a0); }
//= i32 SDL_QueueAudio(i32, ptr, i32) = sdl_SDL_QueueAudio
int sdl_SDL_QueueAudio(int a0, void * a1, uint32_t a2) { return SDL_QueueAudio(a0, a1, a2); }
//= i32 SDL_DequeueAudio(i32, ptr, i32) = sdl_SDL_DequeueAudio
uint32_t sdl_SDL_DequeueAudio(int a0, void * a1, uint32_t a2) { return SDL_DequeueAudio(a0, a1, a2); }
//= i32 SDL_GetQueuedAudioSize(i32) = sdl_SDL_GetQueuedAudioSize
uint32_t sdl_SDL_GetQueuedAudioSize(int a0) { return SDL_GetQueuedAudioSize(a0); }
//= void SDL_ClearQueuedAudio(i32) = sdl_SDL_ClearQueuedAudio
void sdl_SDL_ClearQueuedAudio(int a0) { SDL_ClearQueuedAudio(a0); }
//= i32 SDL_AudioInit(ptr) = sdl_SDL_AudioInit
int sdl_SDL_AudioInit(void * a0) { return SDL_AudioInit(a0); }
//= void SDL_AudioQuit() = sdl_SDL_AudioQuit
void sdl_SDL_AudioQuit(void) { SDL_AudioQuit(); }
//= i32 SDL_GetNumAudioDrivers() = sdl_SDL_GetNumAudioDrivers
int sdl_SDL_GetNumAudioDrivers(void) { return SDL_GetNumAudioDrivers(); }
//= i32 SDL_GetAudioDriver(i32) = sdl_SDL_GetAudioDriver
uint32_t sdl_SDL_GetAudioDriver(int a0) { return bl_sdl_text(SDL_GetAudioDriver(a0)); }
//= i32 SDL_GetCurrentAudioDriver() = sdl_SDL_GetCurrentAudioDriver
uint32_t sdl_SDL_GetCurrentAudioDriver(void) { return bl_sdl_text(SDL_GetCurrentAudioDriver()); }
//= i32 SDL_GetNumAudioDevices(i32) = sdl_SDL_GetNumAudioDevices
int sdl_SDL_GetNumAudioDevices(int a0) { return SDL_GetNumAudioDevices(a0); }
//= i32 SDL_GetAudioDeviceName(i32, i32) = sdl_SDL_GetAudioDeviceName
uint32_t sdl_SDL_GetAudioDeviceName(int a0, int a1) { return bl_sdl_text(SDL_GetAudioDeviceName(a0, a1)); }
//= void SDL_MixAudioFormat(ptr, ptr, i32, i32, i32) = sdl_SDL_MixAudioFormat
void sdl_SDL_MixAudioFormat(void * a0, void * a1, int a2, uint32_t a3, int a4) { SDL_MixAudioFormat(a0, a1, a2, a3, a4); }
//= void SDL_MixAudio(ptr, ptr, i32, i32) = sdl_SDL_MixAudio
void sdl_SDL_MixAudio(void * a0, void * a1, uint32_t a2, int a3) { SDL_MixAudio(a0, a1, a2, a3); }
//= i32 SDL_NewAudioStream(i32, i8, i32, i32, i8, i32) = sdl_SDL_NewAudioStream
uint32_t sdl_SDL_NewAudioStream(int a0, uint8_t a1, int a2, int a3, uint8_t a4, int a5) { return HANDLE(SDL_NewAudioStream(a0, a1, a2, a3, a4, a5)); }
//= i32 SDL_AudioStreamPut(i32, ptr, i32) = sdl_SDL_AudioStreamPut
int sdl_SDL_AudioStreamPut(uint32_t a0, void * a1, int a2) { return SDL_AudioStreamPut(BACK(a0), a1, a2); }
//= i32 SDL_AudioStreamGet(i32, ptr, i32) = sdl_SDL_AudioStreamGet
int sdl_SDL_AudioStreamGet(uint32_t a0, void * a1, int a2) { return SDL_AudioStreamGet(BACK(a0), a1, a2); }
//= i32 SDL_AudioStreamAvailable(i32) = sdl_SDL_AudioStreamAvailable
int sdl_SDL_AudioStreamAvailable(uint32_t a0) { return SDL_AudioStreamAvailable(BACK(a0)); }
//= i32 SDL_AudioStreamFlush(i32) = sdl_SDL_AudioStreamFlush
int sdl_SDL_AudioStreamFlush(uint32_t a0) { return SDL_AudioStreamFlush(BACK(a0)); }
//= void SDL_AudioStreamClear(i32) = sdl_SDL_AudioStreamClear
void sdl_SDL_AudioStreamClear(uint32_t a0) { SDL_AudioStreamClear(BACK(a0)); }
//= void SDL_FreeAudioStream(i32) = sdl_SDL_FreeAudioStream
void sdl_SDL_FreeAudioStream(uint32_t a0) { SDL_FreeAudioStream(BACK(a0)); }
//= i32 SDL_NumJoysticks() = sdl_SDL_NumJoysticks
int sdl_SDL_NumJoysticks(void) { return SDL_NumJoysticks(); }
//= i32 SDL_IsGameController(i32) = sdl_SDL_IsGameController
int sdl_SDL_IsGameController(int a0) { return SDL_IsGameController(a0); }
//= i32 SDL_GameControllerOpen(i32) = sdl_SDL_GameControllerOpen
uint32_t sdl_SDL_GameControllerOpen(int a0) { return HANDLE(SDL_GameControllerOpen(a0)); }
//= void SDL_GameControllerClose(i32) = sdl_SDL_GameControllerClose
void sdl_SDL_GameControllerClose(uint32_t a0) { SDL_GameControllerClose(BACK(a0)); }
//= i32 SDL_GameControllerGetAttached(i32) = sdl_SDL_GameControllerGetAttached
int sdl_SDL_GameControllerGetAttached(uint32_t a0) { return SDL_GameControllerGetAttached(BACK(a0)); }
//= void SDL_GameControllerUpdate() = sdl_SDL_GameControllerUpdate
void sdl_SDL_GameControllerUpdate(void) { SDL_GameControllerUpdate(); }
//= i32 SDL_GameControllerEventState(i32) = sdl_SDL_GameControllerEventState
int sdl_SDL_GameControllerEventState(int a0) { return SDL_GameControllerEventState(a0); }
//= i32 SDL_JoystickEventState(i32) = sdl_SDL_JoystickEventState
int sdl_SDL_JoystickEventState(int a0) { return SDL_JoystickEventState(a0); }
//= i8 SDL_GameControllerGetButton(i32, i32) = sdl_SDL_GameControllerGetButton
uint8_t sdl_SDL_GameControllerGetButton(uint32_t a0, int a1) { return SDL_GameControllerGetButton(BACK(a0), a1); }
//= s16 SDL_GameControllerGetAxis(i32, i32) = sdl_SDL_GameControllerGetAxis
int16_t sdl_SDL_GameControllerGetAxis(uint32_t a0, int a1) { return SDL_GameControllerGetAxis(BACK(a0), a1); }
//= i32 SDL_JoystickOpen(i32) = sdl_SDL_JoystickOpen
uint32_t sdl_SDL_JoystickOpen(int a0) { return HANDLE(SDL_JoystickOpen(a0)); }
//= void SDL_JoystickClose(i32) = sdl_SDL_JoystickClose
void sdl_SDL_JoystickClose(uint32_t a0) { SDL_JoystickClose(BACK(a0)); }
//= void SDL_JoystickUpdate() = sdl_SDL_JoystickUpdate
void sdl_SDL_JoystickUpdate(void) { SDL_JoystickUpdate(); }
//= i32 SDL_JoystickGetAttached(i32) = sdl_SDL_JoystickGetAttached
int sdl_SDL_JoystickGetAttached(uint32_t a0) { return SDL_JoystickGetAttached(BACK(a0)); }
//= i32 SDL_JoystickName(i32) = sdl_SDL_JoystickName
uint32_t sdl_SDL_JoystickName(uint32_t a0) { return bl_sdl_text(SDL_JoystickName(BACK(a0))); }
//= i32 SDL_GameControllerName(i32) = sdl_SDL_GameControllerName
uint32_t sdl_SDL_GameControllerName(uint32_t a0) { return bl_sdl_text(SDL_GameControllerName(BACK(a0))); }
//= i32 SDL_JoystickNameForIndex(i32) = sdl_SDL_JoystickNameForIndex
uint32_t sdl_SDL_JoystickNameForIndex(int a0) { return bl_sdl_text(SDL_JoystickNameForIndex(a0)); }
//= i32 SDL_GameControllerNameForIndex(i32) = sdl_SDL_GameControllerNameForIndex
uint32_t sdl_SDL_GameControllerNameForIndex(int a0) { return bl_sdl_text(SDL_GameControllerNameForIndex(a0)); }
//= i32 SDL_JoystickInstanceID(i32) = sdl_SDL_JoystickInstanceID
int sdl_SDL_JoystickInstanceID(uint32_t a0) { return SDL_JoystickInstanceID(BACK(a0)); }
//= i32 SDL_JoystickFromInstanceID(i32) = sdl_SDL_JoystickFromInstanceID
uint32_t sdl_SDL_JoystickFromInstanceID(int a0) { return HANDLE(SDL_JoystickFromInstanceID(a0)); }
//= i32 SDL_GameControllerFromInstanceID(i32) = sdl_SDL_GameControllerFromInstanceID
uint32_t sdl_SDL_GameControllerFromInstanceID(int a0) { return HANDLE(SDL_GameControllerFromInstanceID(a0)); }
//= i32 SDL_GameControllerGetJoystick(i32) = sdl_SDL_GameControllerGetJoystick
uint32_t sdl_SDL_GameControllerGetJoystick(uint32_t a0) { return HANDLE(SDL_GameControllerGetJoystick(BACK(a0))); }
//= i32 SDL_JoystickNumAxes(i32) = sdl_SDL_JoystickNumAxes
int sdl_SDL_JoystickNumAxes(uint32_t a0) { return SDL_JoystickNumAxes(BACK(a0)); }
//= i32 SDL_JoystickNumButtons(i32) = sdl_SDL_JoystickNumButtons
int sdl_SDL_JoystickNumButtons(uint32_t a0) { return SDL_JoystickNumButtons(BACK(a0)); }
//= i32 SDL_JoystickNumHats(i32) = sdl_SDL_JoystickNumHats
int sdl_SDL_JoystickNumHats(uint32_t a0) { return SDL_JoystickNumHats(BACK(a0)); }
//= i32 SDL_JoystickNumBalls(i32) = sdl_SDL_JoystickNumBalls
int sdl_SDL_JoystickNumBalls(uint32_t a0) { return SDL_JoystickNumBalls(BACK(a0)); }
//= s16 SDL_JoystickGetAxis(i32, i32) = sdl_SDL_JoystickGetAxis
int16_t sdl_SDL_JoystickGetAxis(uint32_t a0, int a1) { return SDL_JoystickGetAxis(BACK(a0), a1); }
//= i8 SDL_JoystickGetButton(i32, i32) = sdl_SDL_JoystickGetButton
uint8_t sdl_SDL_JoystickGetButton(uint32_t a0, int a1) { return SDL_JoystickGetButton(BACK(a0), a1); }
//= i8 SDL_JoystickGetHat(i32, i32) = sdl_SDL_JoystickGetHat
uint8_t sdl_SDL_JoystickGetHat(uint32_t a0, int a1) { return SDL_JoystickGetHat(BACK(a0), a1); }
//= i32 SDL_JoystickGetBall(i32, i32, ptr, ptr) = sdl_SDL_JoystickGetBall
int sdl_SDL_JoystickGetBall(uint32_t a0, int a1, void * a2, void * a3) { return SDL_JoystickGetBall(BACK(a0), a1, a2, a3); }
//= i32 SDL_JoystickCurrentPowerLevel(i32) = sdl_SDL_JoystickCurrentPowerLevel
int sdl_SDL_JoystickCurrentPowerLevel(uint32_t a0) { return SDL_JoystickCurrentPowerLevel(BACK(a0)); }
//= i32 SDL_JoystickIsHaptic(i32) = sdl_SDL_JoystickIsHaptic
int sdl_SDL_JoystickIsHaptic(uint32_t a0) { return SDL_JoystickIsHaptic(BACK(a0)); }
//= i32 SDL_GameControllerAddMapping(ptr) = sdl_SDL_GameControllerAddMapping
int sdl_SDL_GameControllerAddMapping(void * a0) { return SDL_GameControllerAddMapping(a0); }
//= i32 SDL_GameControllerNumMappings() = sdl_SDL_GameControllerNumMappings
int sdl_SDL_GameControllerNumMappings(void) { return SDL_GameControllerNumMappings(); }
//= i32 SDL_GameControllerGetStringForAxis(i32) = sdl_SDL_GameControllerGetStringForAxis
uint32_t sdl_SDL_GameControllerGetStringForAxis(int a0) { return bl_sdl_text(SDL_GameControllerGetStringForAxis(a0)); }
//= i32 SDL_GameControllerGetStringForButton(i32) = sdl_SDL_GameControllerGetStringForButton
uint32_t sdl_SDL_GameControllerGetStringForButton(int a0) { return bl_sdl_text(SDL_GameControllerGetStringForButton(a0)); }
//= i32 SDL_GameControllerGetAxisFromString(ptr) = sdl_SDL_GameControllerGetAxisFromString
int sdl_SDL_GameControllerGetAxisFromString(void * a0) { return SDL_GameControllerGetAxisFromString(a0); }
//= i32 SDL_GameControllerGetButtonFromString(ptr) = sdl_SDL_GameControllerGetButtonFromString
int sdl_SDL_GameControllerGetButtonFromString(void * a0) { return SDL_GameControllerGetButtonFromString(a0); }
//= i16 SDL_JoystickGetDeviceVendor(i32) = sdl_SDL_JoystickGetDeviceVendor
uint16_t sdl_SDL_JoystickGetDeviceVendor(int a0) { return SDL_JoystickGetDeviceVendor(a0); }
//= i16 SDL_JoystickGetDeviceProduct(i32) = sdl_SDL_JoystickGetDeviceProduct
uint16_t sdl_SDL_JoystickGetDeviceProduct(int a0) { return SDL_JoystickGetDeviceProduct(a0); }
//= i16 SDL_JoystickGetDeviceProductVersion(i32) = sdl_SDL_JoystickGetDeviceProductVersion
uint16_t sdl_SDL_JoystickGetDeviceProductVersion(int a0) { return SDL_JoystickGetDeviceProductVersion(a0); }
//= i16 SDL_JoystickGetVendor(i32) = sdl_SDL_JoystickGetVendor
uint16_t sdl_SDL_JoystickGetVendor(uint32_t a0) { return SDL_JoystickGetVendor(BACK(a0)); }
//= i16 SDL_JoystickGetProduct(i32) = sdl_SDL_JoystickGetProduct
uint16_t sdl_SDL_JoystickGetProduct(uint32_t a0) { return SDL_JoystickGetProduct(BACK(a0)); }
//= i16 SDL_JoystickGetProductVersion(i32) = sdl_SDL_JoystickGetProductVersion
uint16_t sdl_SDL_JoystickGetProductVersion(uint32_t a0) { return SDL_JoystickGetProductVersion(BACK(a0)); }
//= i16 SDL_GameControllerGetVendor(i32) = sdl_SDL_GameControllerGetVendor
uint16_t sdl_SDL_GameControllerGetVendor(uint32_t a0) { return SDL_GameControllerGetVendor(BACK(a0)); }
//= i16 SDL_GameControllerGetProduct(i32) = sdl_SDL_GameControllerGetProduct
uint16_t sdl_SDL_GameControllerGetProduct(uint32_t a0) { return SDL_GameControllerGetProduct(BACK(a0)); }
//= i16 SDL_GameControllerGetProductVersion(i32) = sdl_SDL_GameControllerGetProductVersion
uint16_t sdl_SDL_GameControllerGetProductVersion(uint32_t a0) { return SDL_GameControllerGetProductVersion(BACK(a0)); }
//= i16 SDL_JoystickGetFirmwareVersion(i32) = sdl_SDL_JoystickGetFirmwareVersion
uint16_t sdl_SDL_JoystickGetFirmwareVersion(uint32_t a0) { return SDL_JoystickGetFirmwareVersion(BACK(a0)); }
//= i16 SDL_GameControllerGetFirmwareVersion(i32) = sdl_SDL_GameControllerGetFirmwareVersion
uint16_t sdl_SDL_GameControllerGetFirmwareVersion(uint32_t a0) { return SDL_GameControllerGetFirmwareVersion(BACK(a0)); }
//= i32 SDL_JoystickGetSerial(i32) = sdl_SDL_JoystickGetSerial
uint32_t sdl_SDL_JoystickGetSerial(uint32_t a0) { return bl_sdl_text(SDL_JoystickGetSerial(BACK(a0))); }
//= i32 SDL_GameControllerGetSerial(i32) = sdl_SDL_GameControllerGetSerial
uint32_t sdl_SDL_GameControllerGetSerial(uint32_t a0) { return bl_sdl_text(SDL_GameControllerGetSerial(BACK(a0))); }
//= i32 SDL_JoystickPathForIndex(i32) = sdl_SDL_JoystickPathForIndex
uint32_t sdl_SDL_JoystickPathForIndex(int a0) { return bl_sdl_text(SDL_JoystickPathForIndex(a0)); }
//= i32 SDL_JoystickPath(i32) = sdl_SDL_JoystickPath
uint32_t sdl_SDL_JoystickPath(uint32_t a0) { return bl_sdl_text(SDL_JoystickPath(BACK(a0))); }
//= i32 SDL_GameControllerPathForIndex(i32) = sdl_SDL_GameControllerPathForIndex
uint32_t sdl_SDL_GameControllerPathForIndex(int a0) { return bl_sdl_text(SDL_GameControllerPathForIndex(a0)); }
//= i32 SDL_GameControllerPath(i32) = sdl_SDL_GameControllerPath
uint32_t sdl_SDL_GameControllerPath(uint32_t a0) { return bl_sdl_text(SDL_GameControllerPath(BACK(a0))); }
//= q64 SDL_GameControllerGetSteamHandle(i32) = sdl_SDL_GameControllerGetSteamHandle
int64_t sdl_SDL_GameControllerGetSteamHandle(uint32_t a0) { return SDL_GameControllerGetSteamHandle(BACK(a0)); }
//= i32 SDL_GameControllerGetAppleSFSymbolsNameForButton(i32, i32) = sdl_SDL_GameControllerGetAppleSFSymbolsNameForButton
uint32_t sdl_SDL_GameControllerGetAppleSFSymbolsNameForButton(uint32_t a0, int a1) { return bl_sdl_text(SDL_GameControllerGetAppleSFSymbolsNameForButton(BACK(a0), a1)); }
//= i32 SDL_GameControllerGetAppleSFSymbolsNameForAxis(i32, i32) = sdl_SDL_GameControllerGetAppleSFSymbolsNameForAxis
uint32_t sdl_SDL_GameControllerGetAppleSFSymbolsNameForAxis(uint32_t a0, int a1) { return bl_sdl_text(SDL_GameControllerGetAppleSFSymbolsNameForAxis(BACK(a0), a1)); }
//= void SDL_LockJoysticks() = sdl_SDL_LockJoysticks
void sdl_SDL_LockJoysticks(void) { SDL_LockJoysticks(); }
//= void SDL_UnlockJoysticks() = sdl_SDL_UnlockJoysticks
void sdl_SDL_UnlockJoysticks(void) { SDL_UnlockJoysticks(); }
//= i32 SDL_JoystickGetDeviceType(i32) = sdl_SDL_JoystickGetDeviceType
int sdl_SDL_JoystickGetDeviceType(int a0) { return SDL_JoystickGetDeviceType(a0); }
//= i32 SDL_JoystickGetType(i32) = sdl_SDL_JoystickGetType
int sdl_SDL_JoystickGetType(uint32_t a0) { return SDL_JoystickGetType(BACK(a0)); }
//= i32 SDL_JoystickGetDeviceInstanceID(i32) = sdl_SDL_JoystickGetDeviceInstanceID
int sdl_SDL_JoystickGetDeviceInstanceID(int a0) { return SDL_JoystickGetDeviceInstanceID(a0); }
//= i32 SDL_GameControllerTypeForIndex(i32) = sdl_SDL_GameControllerTypeForIndex
int sdl_SDL_GameControllerTypeForIndex(int a0) { return SDL_GameControllerTypeForIndex(a0); }
//= i32 SDL_GameControllerGetType(i32) = sdl_SDL_GameControllerGetType
int sdl_SDL_GameControllerGetType(uint32_t a0) { return SDL_GameControllerGetType(BACK(a0)); }
//= i32 SDL_JoystickGetAxisInitialState(i32, i32, ptr) = sdl_SDL_JoystickGetAxisInitialState
int sdl_SDL_JoystickGetAxisInitialState(uint32_t a0, int a1, void * a2) { return SDL_JoystickGetAxisInitialState(BACK(a0), a1, a2); }
//= i32 SDL_JoystickGetDevicePlayerIndex(i32) = sdl_SDL_JoystickGetDevicePlayerIndex
int sdl_SDL_JoystickGetDevicePlayerIndex(int a0) { return SDL_JoystickGetDevicePlayerIndex(a0); }
//= i32 SDL_JoystickGetPlayerIndex(i32) = sdl_SDL_JoystickGetPlayerIndex
int sdl_SDL_JoystickGetPlayerIndex(uint32_t a0) { return SDL_JoystickGetPlayerIndex(BACK(a0)); }
//= i32 SDL_GameControllerGetPlayerIndex(i32) = sdl_SDL_GameControllerGetPlayerIndex
int sdl_SDL_GameControllerGetPlayerIndex(uint32_t a0) { return SDL_GameControllerGetPlayerIndex(BACK(a0)); }
//= void SDL_JoystickSetPlayerIndex(i32, i32) = sdl_SDL_JoystickSetPlayerIndex
void sdl_SDL_JoystickSetPlayerIndex(uint32_t a0, int a1) { SDL_JoystickSetPlayerIndex(BACK(a0), a1); }
//= void SDL_GameControllerSetPlayerIndex(i32, i32) = sdl_SDL_GameControllerSetPlayerIndex
void sdl_SDL_GameControllerSetPlayerIndex(uint32_t a0, int a1) { SDL_GameControllerSetPlayerIndex(BACK(a0), a1); }
//= i32 SDL_JoystickFromPlayerIndex(i32) = sdl_SDL_JoystickFromPlayerIndex
uint32_t sdl_SDL_JoystickFromPlayerIndex(int a0) { return HANDLE(SDL_JoystickFromPlayerIndex(a0)); }
//= i32 SDL_GameControllerFromPlayerIndex(i32) = sdl_SDL_GameControllerFromPlayerIndex
uint32_t sdl_SDL_GameControllerFromPlayerIndex(int a0) { return HANDLE(SDL_GameControllerFromPlayerIndex(a0)); }
//= i32 SDL_GameControllerHasAxis(i32, i32) = sdl_SDL_GameControllerHasAxis
int sdl_SDL_GameControllerHasAxis(uint32_t a0, int a1) { return SDL_GameControllerHasAxis(BACK(a0), a1); }
//= i32 SDL_GameControllerHasButton(i32, i32) = sdl_SDL_GameControllerHasButton
int sdl_SDL_GameControllerHasButton(uint32_t a0, int a1) { return SDL_GameControllerHasButton(BACK(a0), a1); }
//= i32 SDL_JoystickRumble(i32, i16, i16, i32) = sdl_SDL_JoystickRumble
int sdl_SDL_JoystickRumble(uint32_t a0, uint16_t a1, uint16_t a2, uint32_t a3) { return SDL_JoystickRumble(BACK(a0), a1, a2, a3); }
//= i32 SDL_JoystickRumbleTriggers(i32, i16, i16, i32) = sdl_SDL_JoystickRumbleTriggers
int sdl_SDL_JoystickRumbleTriggers(uint32_t a0, uint16_t a1, uint16_t a2, uint32_t a3) { return SDL_JoystickRumbleTriggers(BACK(a0), a1, a2, a3); }
//= i32 SDL_GameControllerRumble(i32, i16, i16, i32) = sdl_SDL_GameControllerRumble
int sdl_SDL_GameControllerRumble(uint32_t a0, uint16_t a1, uint16_t a2, uint32_t a3) { return SDL_GameControllerRumble(BACK(a0), a1, a2, a3); }
//= i32 SDL_GameControllerRumbleTriggers(i32, i16, i16, i32) = sdl_SDL_GameControllerRumbleTriggers
int sdl_SDL_GameControllerRumbleTriggers(uint32_t a0, uint16_t a1, uint16_t a2, uint32_t a3) { return SDL_GameControllerRumbleTriggers(BACK(a0), a1, a2, a3); }
//= i32 SDL_JoystickHasRumble(i32) = sdl_SDL_JoystickHasRumble
int sdl_SDL_JoystickHasRumble(uint32_t a0) { return SDL_JoystickHasRumble(BACK(a0)); }
//= i32 SDL_JoystickHasRumbleTriggers(i32) = sdl_SDL_JoystickHasRumbleTriggers
int sdl_SDL_JoystickHasRumbleTriggers(uint32_t a0) { return SDL_JoystickHasRumbleTriggers(BACK(a0)); }
//= i32 SDL_GameControllerHasRumble(i32) = sdl_SDL_GameControllerHasRumble
int sdl_SDL_GameControllerHasRumble(uint32_t a0) { return SDL_GameControllerHasRumble(BACK(a0)); }
//= i32 SDL_GameControllerHasRumbleTriggers(i32) = sdl_SDL_GameControllerHasRumbleTriggers
int sdl_SDL_GameControllerHasRumbleTriggers(uint32_t a0) { return SDL_GameControllerHasRumbleTriggers(BACK(a0)); }
//= i32 SDL_JoystickHasLED(i32) = sdl_SDL_JoystickHasLED
int sdl_SDL_JoystickHasLED(uint32_t a0) { return SDL_JoystickHasLED(BACK(a0)); }
//= i32 SDL_JoystickSetLED(i32, i8, i8, i8) = sdl_SDL_JoystickSetLED
int sdl_SDL_JoystickSetLED(uint32_t a0, uint8_t a1, uint8_t a2, uint8_t a3) { return SDL_JoystickSetLED(BACK(a0), a1, a2, a3); }
//= i32 SDL_GameControllerHasLED(i32) = sdl_SDL_GameControllerHasLED
int sdl_SDL_GameControllerHasLED(uint32_t a0) { return SDL_GameControllerHasLED(BACK(a0)); }
//= i32 SDL_GameControllerSetLED(i32, i8, i8, i8) = sdl_SDL_GameControllerSetLED
int sdl_SDL_GameControllerSetLED(uint32_t a0, uint8_t a1, uint8_t a2, uint8_t a3) { return SDL_GameControllerSetLED(BACK(a0), a1, a2, a3); }
//= i32 SDL_JoystickSendEffect(i32, ptr, i32) = sdl_SDL_JoystickSendEffect
int sdl_SDL_JoystickSendEffect(uint32_t a0, void * a1, int a2) { return SDL_JoystickSendEffect(BACK(a0), a1, a2); }
//= i32 SDL_GameControllerSendEffect(i32, ptr, i32) = sdl_SDL_GameControllerSendEffect
int sdl_SDL_GameControllerSendEffect(uint32_t a0, void * a1, int a2) { return SDL_GameControllerSendEffect(BACK(a0), a1, a2); }
//= i32 SDL_GameControllerGetNumTouchpads(i32) = sdl_SDL_GameControllerGetNumTouchpads
int sdl_SDL_GameControllerGetNumTouchpads(uint32_t a0) { return SDL_GameControllerGetNumTouchpads(BACK(a0)); }
//= i32 SDL_GameControllerGetNumTouchpadFingers(i32, i32) = sdl_SDL_GameControllerGetNumTouchpadFingers
int sdl_SDL_GameControllerGetNumTouchpadFingers(uint32_t a0, int a1) { return SDL_GameControllerGetNumTouchpadFingers(BACK(a0), a1); }
//= i32 SDL_GameControllerGetTouchpadFinger(i32, i32, i32, ptr, ptr, ptr, ptr) = sdl_SDL_GameControllerGetTouchpadFinger
int sdl_SDL_GameControllerGetTouchpadFinger(uint32_t a0, int a1, int a2, void * a3, void * a4, void * a5, void * a6) { return SDL_GameControllerGetTouchpadFinger(BACK(a0), a1, a2, a3, a4, a5, a6); }
//= i32 SDL_GameControllerHasSensor(i32, i32) = sdl_SDL_GameControllerHasSensor
int sdl_SDL_GameControllerHasSensor(uint32_t a0, int a1) { return SDL_GameControllerHasSensor(BACK(a0), a1); }
//= i32 SDL_GameControllerSetSensorEnabled(i32, i32, i32) = sdl_SDL_GameControllerSetSensorEnabled
int sdl_SDL_GameControllerSetSensorEnabled(uint32_t a0, int a1, int a2) { return SDL_GameControllerSetSensorEnabled(BACK(a0), a1, a2); }
//= i32 SDL_GameControllerIsSensorEnabled(i32, i32) = sdl_SDL_GameControllerIsSensorEnabled
int sdl_SDL_GameControllerIsSensorEnabled(uint32_t a0, int a1) { return SDL_GameControllerIsSensorEnabled(BACK(a0), a1); }
//= i32 SDL_GameControllerGetSensorData(i32, i32, ptr, i32) = sdl_SDL_GameControllerGetSensorData
int sdl_SDL_GameControllerGetSensorData(uint32_t a0, int a1, void * a2, int a3) { return SDL_GameControllerGetSensorData(BACK(a0), a1, a2, a3); }
//= i32 SDL_GameControllerGetSensorDataWithTimestamp(i32, i32, ptr, ptr, i32) = sdl_SDL_GameControllerGetSensorDataWithTimestamp
int sdl_SDL_GameControllerGetSensorDataWithTimestamp(uint32_t a0, int a1, void * a2, void * a3, int a4) { return SDL_GameControllerGetSensorDataWithTimestamp(BACK(a0), a1, a2, a3, a4); }
//= float SDL_GameControllerGetSensorDataRate(i32, i32) = sdl_SDL_GameControllerGetSensorDataRate
float sdl_SDL_GameControllerGetSensorDataRate(uint32_t a0, int a1) { return SDL_GameControllerGetSensorDataRate(BACK(a0), a1); }
//= i32 SDL_JoystickAttachVirtual(i32, i32, i32, i32) = sdl_SDL_JoystickAttachVirtual
int sdl_SDL_JoystickAttachVirtual(int a0, int a1, int a2, int a3) { return SDL_JoystickAttachVirtual(a0, a1, a2, a3); }
//= i32 SDL_JoystickDetachVirtual(i32) = sdl_SDL_JoystickDetachVirtual
int sdl_SDL_JoystickDetachVirtual(int a0) { return SDL_JoystickDetachVirtual(a0); }
//= i32 SDL_JoystickIsVirtual(i32) = sdl_SDL_JoystickIsVirtual
int sdl_SDL_JoystickIsVirtual(int a0) { return SDL_JoystickIsVirtual(a0); }
//= i32 SDL_JoystickSetVirtualAxis(i32, i32, s16) = sdl_SDL_JoystickSetVirtualAxis
int sdl_SDL_JoystickSetVirtualAxis(uint32_t a0, int a1, int16_t a2) { return SDL_JoystickSetVirtualAxis(BACK(a0), a1, a2); }
//= i32 SDL_JoystickSetVirtualButton(i32, i32, i8) = sdl_SDL_JoystickSetVirtualButton
int sdl_SDL_JoystickSetVirtualButton(uint32_t a0, int a1, uint8_t a2) { return SDL_JoystickSetVirtualButton(BACK(a0), a1, a2); }
//= i32 SDL_JoystickSetVirtualHat(i32, i32, i8) = sdl_SDL_JoystickSetVirtualHat
int sdl_SDL_JoystickSetVirtualHat(uint32_t a0, int a1, uint8_t a2) { return SDL_JoystickSetVirtualHat(BACK(a0), a1, a2); }
//= i32 SDL_NumSensors() = sdl_SDL_NumSensors
int sdl_SDL_NumSensors(void) { return SDL_NumSensors(); }
//= i32 SDL_SensorGetDeviceName(i32) = sdl_SDL_SensorGetDeviceName
uint32_t sdl_SDL_SensorGetDeviceName(int a0) { return bl_sdl_text(SDL_SensorGetDeviceName(a0)); }
//= i32 SDL_SensorGetDeviceType(i32) = sdl_SDL_SensorGetDeviceType
int sdl_SDL_SensorGetDeviceType(int a0) { return SDL_SensorGetDeviceType(a0); }
//= i32 SDL_SensorGetDeviceNonPortableType(i32) = sdl_SDL_SensorGetDeviceNonPortableType
int sdl_SDL_SensorGetDeviceNonPortableType(int a0) { return SDL_SensorGetDeviceNonPortableType(a0); }
//= i32 SDL_SensorGetDeviceInstanceID(i32) = sdl_SDL_SensorGetDeviceInstanceID
int sdl_SDL_SensorGetDeviceInstanceID(int a0) { return SDL_SensorGetDeviceInstanceID(a0); }
//= i32 SDL_SensorOpen(i32) = sdl_SDL_SensorOpen
uint32_t sdl_SDL_SensorOpen(int a0) { return HANDLE(SDL_SensorOpen(a0)); }
//= i32 SDL_SensorFromInstanceID(i32) = sdl_SDL_SensorFromInstanceID
uint32_t sdl_SDL_SensorFromInstanceID(int a0) { return HANDLE(SDL_SensorFromInstanceID(a0)); }
//= i32 SDL_SensorGetName(i32) = sdl_SDL_SensorGetName
uint32_t sdl_SDL_SensorGetName(uint32_t a0) { return bl_sdl_text(SDL_SensorGetName(BACK(a0))); }
//= i32 SDL_SensorGetType(i32) = sdl_SDL_SensorGetType
int sdl_SDL_SensorGetType(uint32_t a0) { return SDL_SensorGetType(BACK(a0)); }
//= i32 SDL_SensorGetNonPortableType(i32) = sdl_SDL_SensorGetNonPortableType
int sdl_SDL_SensorGetNonPortableType(uint32_t a0) { return SDL_SensorGetNonPortableType(BACK(a0)); }
//= i32 SDL_SensorGetInstanceID(i32) = sdl_SDL_SensorGetInstanceID
int sdl_SDL_SensorGetInstanceID(uint32_t a0) { return SDL_SensorGetInstanceID(BACK(a0)); }
//= i32 SDL_SensorGetData(i32, ptr, i32) = sdl_SDL_SensorGetData
int sdl_SDL_SensorGetData(uint32_t a0, void * a1, int a2) { return SDL_SensorGetData(BACK(a0), a1, a2); }
//= i32 SDL_SensorGetDataWithTimestamp(i32, ptr, ptr, i32) = sdl_SDL_SensorGetDataWithTimestamp
int sdl_SDL_SensorGetDataWithTimestamp(uint32_t a0, void * a1, void * a2, int a3) { return SDL_SensorGetDataWithTimestamp(BACK(a0), a1, a2, a3); }
//= void SDL_SensorClose(i32) = sdl_SDL_SensorClose
void sdl_SDL_SensorClose(uint32_t a0) { SDL_SensorClose(BACK(a0)); }
//= void SDL_SensorUpdate() = sdl_SDL_SensorUpdate
void sdl_SDL_SensorUpdate(void) { SDL_SensorUpdate(); }
//= void SDL_LockSensors() = sdl_SDL_LockSensors
void sdl_SDL_LockSensors(void) { SDL_LockSensors(); }
//= void SDL_UnlockSensors() = sdl_SDL_UnlockSensors
void sdl_SDL_UnlockSensors(void) { SDL_UnlockSensors(); }
//= i32 SDL_hid_init() => 0
//= i32 SDL_hid_exit() => 0
//= i32 SDL_hid_device_change_count() => 0
//= ptr SDL_hid_enumerate(i32, i32) => 0
//= void SDL_hid_free_enumeration(ptr) => 0
//= ptr SDL_hid_open(i32, i32, ptr) => 0
//= ptr SDL_hid_open_path(ptr, i32) => 0
//= i32 SDL_hid_write(ptr, ptr, i32) => -1
//= i32 SDL_hid_read_timeout(ptr, ptr, i32, i32) => -1
//= i32 SDL_hid_read(ptr, ptr, i32) => -1
//= i32 SDL_hid_set_nonblocking(ptr, i32) => -1
//= i32 SDL_hid_send_feature_report(ptr, ptr, i32) => -1
//= i32 SDL_hid_get_feature_report(ptr, ptr, i32) => -1
//= void SDL_hid_close(ptr) => 0
//= i32 SDL_hid_get_manufacturer_string(ptr, ptr, i32) => -1
//= i32 SDL_hid_get_product_string(ptr, ptr, i32) => -1
//= i32 SDL_hid_get_serial_number_string(ptr, ptr, i32) => -1
//= i32 SDL_hid_get_indexed_string(ptr, i32, ptr, i32) => -1
//= void SDL_hid_ble_scan(i32) => 0
