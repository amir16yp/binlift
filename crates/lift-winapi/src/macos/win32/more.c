// What 64-bit programs have from files that 32-bit programs compile too: the
// shell, the system, security, COM, devices, GDI+, the locale and the registry.
// Where a pointer is written, those files write what the program holds.

// ---- shell.m
//= ptr CommandLineToArgvW(ptr, ptr) = w_CommandLineToArgvW
//= i32 SHGetFolderPathW(i64, i32, i64, i32, ptr) = w_SHGetFolderPathW
//= i32 SHGetSpecialFolderPathW(i64, ptr, i32, i32) = w_SHGetSpecialFolderPathW
//= i32 SHGetKnownFolderPath(ptr, i32, i64, ptr) = w_SHGetKnownFolderPath
//= i32 SHCreateDirectoryExW(i64, ptr, ptr) = w_SHCreateDirectoryExW
//= i64 ShellExecuteW(i64, ptr, ptr, ptr, ptr, i32) = w_ShellExecuteW
//= i32 ShellExecuteExW(ptr) = w_ShellExecuteExW
//= i64 FindExecutableW(ptr, ptr, ptr) = w_FindExecutableW
//= i32 SHFileOperationW(ptr) = w_SHFileOperationW
//= i32 IsUserAnAdmin() = w_IsUserAnAdmin
//= void SHAddToRecentDocs(i32, ptr) => 0
//= i32 SHRestricted(i32) => 0
//= i64 SHAppBarMessage(i32, ptr) => 0
//= void DragFinish(i64) => 0
//= i32 DragQueryFileW(i64, i32, ptr, i32) => 0
//= i32 PathFileExistsW(wstr) = w_PathFileExistsW
//= i32 PathIsDirectoryW(wstr) = w_PathIsDirectoryW
//= i32 PathIsRootW(wstr) = w_PathIsRootW
//= ptr PathFindFileNameW(ptr) = w_PathFindFileNameW
//= ptr PathFindExtensionW(ptr) = w_PathFindExtensionW
//= ptr PathFindNextComponentW(ptr) = w_PathFindNextComponentW
//= ptr PathGetArgsW(ptr) = w_PathGetArgsW
//= void PathRemoveArgsW(ptr) = w_PathRemoveArgsW
//= void PathRemoveExtensionW(ptr) = w_PathRemoveExtensionW
//= i32 PathRemoveFileSpecW(ptr) = w_PathRemoveFileSpecW
//= void PathStripPathW(ptr) = w_PathStripPathW
//= i32 PathStripToRootW(ptr) = w_PathStripToRootW
//= ptr PathAddBackslashW(ptr) = w_PathAddBackslashW
//= ptr PathRemoveBackslashW(ptr) = w_PathRemoveBackslashW
//= void PathRemoveBlanksW(ptr) = w_PathRemoveBlanksW
//= i32 PathUnquoteSpacesW(ptr) = w_PathUnquoteSpacesW
//= i32 PathAppendW(ptr, ptr) = w_PathAppendW
//= ptr PathCombineW(ptr, ptr, ptr) = w_PathCombineW
//= i32 PathGetDriveNumberW(ptr) = w_PathGetDriveNumberW
//= i32 PathIsPrefixW(ptr, ptr) = w_PathIsPrefixW
//= i32 PathCompactPathExW(ptr, ptr, i32, i32) = w_PathCompactPathExW
//= ptr StrStrIW(ptr, ptr) = w_StrStrIW
//= ptr StrRChrW(ptr, ptr, i16) = w_StrRChrW
//= ptr StrPBrkW(ptr, ptr) = w_StrPBrkW
//= i32 StrCmpNW(ptr, ptr, i32) = w_StrCmpNW
//= i32 StrCmpNIW(ptr, ptr, i32) = w_StrCmpNIW
//= i32 StrCmpLogicalW(ptr, ptr) = w_StrCmpLogicalW
//= ptr SHStrDupW(ptr, ptr) = w_duplicate
//= i32 StrTrimA(ptr, ptr) = w_StrTrimA
//= ptr StrFormatByteSizeW(q64, ptr, i32) = w_StrFormatByteSizeW
//= i32 GetFileVersionInfoSizeW(ptr, ptr) = w_GetFileVersionInfoSizeW
//= i32 GetFileVersionInfoW(ptr, i32, i32, ptr) = w_GetFileVersionInfoW
//= i32 VerQueryValueW(ptr, ptr, ptr, ptr) = w_VerQueryValueW
//= i64 SHGetFileInfoW(ptr, i32, ptr, i32, i32) => 0
//= i32 SHCreateItemFromParsingName(ptr, ptr, ptr, ptr) => -2147467259

// ---- system.m
//= i32 GetSystemDirectoryW|GetSystemWow64DirectoryW(ptr, i32) = w_GetSystemDirectoryW
//= i32 GetWindowsDirectoryW|GetSystemWindowsDirectoryW(ptr, i32) = w_GetWindowsDirectoryW
//= i32 ExpandEnvironmentStringsW(ptr, ptr, i32) = w_ExpandEnvironmentStringsW
//= i32 GetComputerNameW(ptr, ptr) = w_GetComputerNameW
//= i32 GetComputerNameExW(i32, ptr, ptr) = w_GetComputerNameExW
//= i32 GetDriveTypeW(ptr) = w_GetDriveTypeW
//= i32 GetLogicalDriveStringsW(i32, ptr) = w_GetLogicalDriveStringsW
//= i32 GetLogicalDriveStringsA(i32, ptr) = w_GetLogicalDriveStringsA
//= i32 GetVolumeInformationA(ptr, ptr, i32, ptr, ptr, ptr, ptr, i32) = w_GetVolumeInformationA
//= i32 GetDiskFreeSpaceExW(ptr, ptr, ptr, ptr) = w_GetDiskFreeSpaceExW
//= i32 GetVolumeInformationW(ptr, ptr, i32, ptr, ptr, ptr, ptr, i32) = w_GetVolumeInformationW
//= i32 QueryDosDeviceW(ptr, ptr, i32) = w_QueryDosDeviceW
//= i32 SearchPathW(ptr, ptr, ptr, i32, ptr, ptr) = w_SearchPathW
//= i32 GetTempFileNameW(ptr, ptr, i32, ptr) = w_GetTempFileNameW
//= ptr lstrcpynW(ptr, ptr, i32) = w_lstrcpynW
//= i32 GetSystemPowerStatus(ptr) = w_GetSystemPowerStatus
//= i32 SetProcessAffinityMask(i64, i64) => 1
//= i32 GetProcessAffinityMask(i64, ptr, ptr) = w_GetProcessAffinityMask
//= i32 GetProcessTimes(i64, ptr, ptr, ptr, ptr) = w_GetProcessTimes
//= i32 ProcessIdToSessionId(i32, ptr) = w_ProcessIdToSessionId
//= i32 DeviceIoControl(i64, i32, ptr, i32, ptr, i32, ptr, ptr) = w_DeviceIoControl
//= i32 K32GetProcessImageFileNameW(i64, ptr, i32) => 0
//= i32 FlushInstructionCache(i64, ptr, i64) => 1
//= i32 GetCPInfoExW(i32, i32, ptr) = w_GetCPInfoExW

// ---- security.m
//= i32 GetUserNameW(ptr, ptr) = w_GetUserNameW
//= i32 OpenProcessToken(i64, i32, ptr) = w_OpenProcessToken
//= i32 GetTokenInformation(i64, i32, ptr, i32, ptr) = w_GetTokenInformation
//= i32 LookupPrivilegeValueW(ptr, ptr, ptr) = w_LookupPrivilegeValueW
//= i32 AdjustTokenPrivileges(i64, i32, ptr, i32, ptr, ptr) = w_AdjustTokenPrivileges
//= i32 LookupAccountSidW(ptr, ptr, ptr, ptr, ptr, ptr, ptr) = w_LookupAccountSidW
//= i32 CreateWellKnownSid(i32, ptr, ptr, ptr) = w_CreateWellKnownSid
//= i64 OpenSCManagerW(ptr, ptr, i32) = w_OpenSCManagerW
//= i64 OpenServiceW(i64, ptr, i32) = w_no_service
//= i32 CloseServiceHandle(i64) => 1
//= i32 ControlService(i64, i32, ptr) => 0
//= i32 StartServiceW(i64, i32, ptr) => 0
//= i32 QueryServiceStatus(i64, ptr) => 0
//= i32 QueryServiceConfigW(i64, ptr, i32, ptr) => 0
//= i32 QueryServiceConfig2W(i64, i32, ptr, i32, ptr) => 0
//= i32 EnumServicesStatusExW(i64, i32, i32, i32, ptr, i32, ptr, ptr, ptr, ptr) => 0
//= i32 GetNamedSecurityInfoW(ptr, i32, i32, ptr, ptr, ptr, ptr, ptr) => 50
//= i32 GetSecurityInfo(i64, i32, i32, ptr, ptr, ptr, ptr, ptr) => 50
//= i32 SetNamedSecurityInfoW(ptr, i32, i32, ptr, ptr, ptr, ptr) => 50
//= i32 GetEffectiveRightsFromAclW(ptr, ptr, ptr) => 50
//= i32 GetInheritanceSourceW(ptr, i32, i32, i32, ptr, i32, ptr, ptr, ptr, ptr) => 50
//= i32 FreeInheritedFromArray(ptr, i32, ptr) => 0
//= void BuildTrusteeWithSidW(ptr, ptr) => 0
//= void MapGenericMask(ptr, ptr) => 0
//= i32 GetSecurityDescriptorControl(ptr, ptr, ptr) => 0
//= i32 GetSecurityDescriptorDacl(ptr, ptr, ptr, ptr) => 0
//= i32 GetSecurityDescriptorSacl(ptr, ptr, ptr, ptr) => 0
//= i32 GetSecurityDescriptorOwner(ptr, ptr, ptr) => 0
//= i32 GetSecurityDescriptorGroup(ptr, ptr, ptr) => 0

// ---- com.m
//= i32 CoInitializeEx(ptr, i32) => 0
//= void CoTaskMemFree(ptr) = crt_free
//= i32 PropVariantClear|VariantClear(ptr) = w_VariantClear
//= void ReleaseStgMedium(ptr) => 0
//= void SysFreeString#6(ptr) = w_SysFreeString
//= i32 SafeArrayGetDim#17(ptr) => 0

// ---- devices.m
//= i64 SetupDiGetClassDevsW(ptr, ptr, i64, i32) => -1
//= i32 SetupDiEnumDeviceInfo(i64, i32, ptr) => 0
//= i32 SetupDiEnumDeviceInterfaces(i64, ptr, ptr, i32, ptr) => 0
//= i32 SetupDiGetDeviceInterfaceDetailW(i64, ptr, ptr, i32, ptr, ptr) => 0
//= i32 SetupDiGetDeviceRegistryPropertyW(i64, ptr, i32, ptr, ptr, i32, ptr) => 0
//= i64 SetupDiOpenDevRegKey(i64, ptr, i32, i32, i32, i32) => -1
//= i32 SetupDiDestroyDeviceInfoList(i64) => 1
//= i32 WTSEnumerateSessionsW(ptr, i32, i32, ptr, ptr) => 0
//= i32 WTSQuerySessionInformationW(ptr, i32, i32, ptr, ptr) => 0
//= i32 WTSDisconnectSession(ptr, i32, i32) => 0
//= void WTSFreeMemory(ptr) => 0
//= i32 GetAdaptersAddresses(i32, i32, ptr, ptr, ptr) => 232
//= i32 GetIfTable(ptr, ptr, i32) => 232
//= i32 GetUName(i16, ptr) => 0
//= i32 NtPowerInformation(i32, ptr, i32, ptr, i32) => -1073741822
//= i32 NtQuerySystemInformation(i32, ptr, i32, ptr) => -1073741822
//= i32 NtSetInformationProcess(i64, i32, ptr, i32) => -1073741822

// ---- gdiplus.m
//= i32 GdiplusStartup(ptr, ptr, ptr) = w_GdiplusStartup
//= void GdiplusShutdown(i64) = gp_nothing
//= ptr GdipAlloc(i64) = crt_malloc
//= void GdipFree(ptr) = crt_free
//= i32 GdipCreateFromHDC(i64, ptr) = w_GdipCreateFromHDC
//= i32 GdipGetImageGraphicsContext(ptr, ptr) = w_GdipGetImageGraphicsContext
//= i32 GdipDeleteGraphics(ptr) = w_GdipDeleteGraphics
//= i32 GdipFlush(ptr, i32) => 0
//= i32 GdipSaveGraphics(ptr, ptr) = w_GdipSaveGraphics
//= i32 GdipRestoreGraphics(ptr, i32) = w_GdipRestoreGraphics
//= i32 GdipGraphicsClear(ptr, i32) = w_GdipGraphicsClear
//= i32 GdipSetSmoothingMode(ptr, i32) = w_GdipSetSmoothingMode
//= i32 GdipSetPixelOffsetMode(ptr, i32) = w_GdipSetPixelOffsetMode
//= i32 GdipSetInterpolationMode|GdipSetCompositingQuality|GdipSetTextRenderingHint(ptr, i32) => 0
//= i32 GdipSetCompositingMode(ptr, i32) = w_GdipSetCompositingMode
//= i32 GdipTranslateWorldTransform(ptr, float, float, i32) = w_GdipTranslateWorldTransform
//= i32 GdipScaleWorldTransform(ptr, float, float, i32) = w_GdipScaleWorldTransform
//= i32 GdipRotateWorldTransform(ptr, float, i32) = w_GdipRotateWorldTransform
//= i32 GdipResetWorldTransform(ptr) = w_GdipResetWorldTransform
//= i32 GdipSetClipPath(ptr, ptr, i32) = w_GdipSetClipPath
//= i32 GdipSetClipRect(ptr, float, float, float, float, i32) = w_GdipSetClipRect
//= i32 GdipCreateSolidFill(i32, ptr) = w_GdipCreateSolidFill
//= i32 GdipDeleteBrush(ptr) = gp_free
//= i32 GdipCreatePen1(i32, float, i32, ptr) = w_GdipCreatePen1
//= i32 GdipSetPenStartCap|GdipSetPenEndCap(ptr, i32) = gp_pen_cap
//= i32 GdipSetPenLineJoin(ptr, i32) = gp_pen_join
//= i32 GdipDeletePen(ptr) = gp_free
//= i32 GdipCreatePath(i32, ptr) = w_GdipCreatePath
//= i32 GdipDeletePath(ptr) = w_GdipDeletePath
//= i32 GdipResetPath(ptr) = w_GdipResetPath
//= i32 GdipStartPathFigure(ptr) = w_GdipStartPathFigure
//= i32 GdipClosePathFigure(ptr) = w_GdipClosePathFigure
//= i32 GdipAddPathLine(ptr, float, float, float, float) = w_GdipAddPathLine
//= i32 GdipAddPathBezier(ptr, float, float, float, float, float, float, float, float) = w_GdipAddPathBezier
//= i32 GdipAddPathArc(ptr, float, float, float, float, float, float) = w_GdipAddPathArc
//= i32 GdipAddPathEllipse(ptr, float, float, float, float) = w_GdipAddPathEllipse
//= i32 GdipAddPathRectangle(ptr, float, float, float, float) = w_GdipAddPathRectangle
//= i32 GdipAddPathPath(ptr, ptr, i32) = w_GdipAddPathPath
//= i32 GdipCreatePathIter(ptr, ptr) = w_GdipCreatePathIter
//= i32 GdipDeletePathIter(ptr) = w_GdipDeletePathIter
//= i32 GdipPathIterNextSubpathPath(ptr, ptr, ptr, ptr) = w_GdipPathIterNextSubpathPath
//= i32 GdipDrawPath(ptr, ptr, ptr) = w_GdipDrawPath
//= i32 GdipFillPath(ptr, ptr, ptr) = w_GdipFillPath
//= i32 GdipDrawLine(ptr, ptr, float, float, float, float) = w_GdipDrawLine
//= i32 GdipDrawEllipse(ptr, ptr, float, float, float, float) = w_GdipDrawEllipse
//= i32 GdipDrawRectangle(ptr, ptr, float, float, float, float) = w_GdipDrawRectangle
//= i32 GdipFillEllipse(ptr, ptr, float, float, float, float) = w_GdipFillEllipse
//= i32 GdipFillRectangle(ptr, ptr, float, float, float, float) = w_GdipFillRectangle
//= i32 GdipFillRectangleI(ptr, ptr, i32, i32, i32, i32) = w_GdipFillRectangleI
//= i32 GdipCreateBitmapFromScan0(i32, i32, i32, i32, ptr, ptr) = w_GdipCreateBitmapFromScan0
//= i32 GdipGetImageWidth(ptr, ptr) = w_GdipGetImageWidth
//= i32 GdipGetImageHeight(ptr, ptr) = w_GdipGetImageHeight
//= i32 GdipDisposeImage(ptr) = w_GdipDisposeImage
//= i32 GdipDrawImageRectI(ptr, ptr, i32, i32, i32, i32) = w_GdipDrawImageRectI
//= i32 GdipBitmapLockBits(ptr, ptr, i32, i32, ptr) = w_GdipBitmapLockBits
//= i32 GdipBitmapUnlockBits(ptr, ptr) = w_GdipBitmapUnlockBits
//= i32 GdipDrawLines(ptr, ptr, ptr, i32) = w_GdipDrawLines
//= i32 GdipFillPolygon(ptr, ptr, ptr, i32, i32) = w_GdipFillPolygon
//= i32 GdipCreateMatrix(ptr) = w_GdipCreateMatrix
//= i32 GdipDeleteMatrix(ptr) = w_GdipDeleteMatrix
//= i32 GdipTranslateMatrix(ptr, float, float, i32) = w_GdipTranslateMatrix
//= i32 GdipScaleMatrix(ptr, float, float, i32) = w_GdipScaleMatrix
//= i32 GdipTransformPath(ptr, ptr) = w_GdipTransformPath
//= i32 GdipSetClipRectI(ptr, i32, i32, i32, i32, i32) = w_GdipSetClipRectI
//= i32 GdipSetPenDashArray(ptr, ptr, i32) => 0

// ---- locale.m
//= i32 GetLocaleInfoEx(ptr, i32, ptr, i32) = w_GetLocaleInfoEx
//= i32 GetDateFormatW(i32, i32, ptr, ptr, ptr, i32) = w_GetDateFormatW
//= i32 GetTimeFormatW(i32, i32, ptr, ptr, ptr, i32) = w_GetTimeFormatW

#include <stdint.h>

typedef uint16_t utf16;
extern utf16 *w_InetNtopW(int, const void *, utf16 *, unsigned long);
//= i32 RegLoadKeyW|RegSaveKeyW|RegRestoreKeyW(i64, ptr, ptr) => 5
//= i32 RegUnLoadKeyW(i64, ptr) => 5
//= ptr InetNtopW(i32, ptr, ptr, i32)
utf16 *x_InetNtopW(int family, const void *address, utf16 *to, uint32_t room) { return w_InetNtopW(family, address, to, room); }
