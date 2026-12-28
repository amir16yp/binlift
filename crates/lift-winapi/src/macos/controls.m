// The standard controls, dialogs made from resources, menus and accelerators
// from resources, and the dialogs for choosing files.
//
// Each control is a window like any other, with a view of macOS where it is.
// The program talks to the window; the view does the work.
//
//= i64 DialogBoxParamW(ptr, ptr, i64, ptr, i64)
//= i64 DialogBoxParamA(ptr, ptr, i64, ptr, i64)
//= i64 DialogBoxIndirectParamW(ptr, ptr, i64, ptr, i64)
//= i64 CreateDialogParamW(ptr, ptr, i64, ptr, i64)
//= i64 CreateDialogParamA(ptr, ptr, i64, ptr, i64)
//= i64 CreateDialogIndirectParamW(ptr, ptr, i64, ptr, i64)
//= i32 EndDialog(i64, i64)
//= i64 DefDlgProcW(i64, i32, i64, i64)
//= i32 IsDialogMessageW(i64, ptr)
//= i64 GetDlgItem(i64, i32)
//= i32 GetDlgCtrlID(i64)
//= i64 GetNextDlgTabItem(i64, i64, i32)
//= i64 SendDlgItemMessageW(i64, i32, i32, i64, i64)
//= i64 SendDlgItemMessageA(i64, i32, i32, i64, i64) = w_SendDlgItemMessageW
//= i32 SetDlgItemTextW(i64, i32, ptr)
//= i32 GetDlgItemTextW(i64, i32, ptr, i32)
//= i32 SetDlgItemInt(i64, i32, i32, i32)
//= i32 GetDlgItemInt(i64, i32, ptr, i32)
//= i32 CheckDlgButton(i64, i32, i32)
//= i32 CheckRadioButton(i64, i32, i32, i32)
//= i32 IsDlgButtonChecked(i64, i32)
//= i32 MapDialogRect(i64, ptr)
//= i64 LoadMenuW(ptr, ptr)
//= i64 LoadMenuA(ptr, ptr)
//= i64 LoadAcceleratorsW(ptr, ptr)
//= i64 LoadAcceleratorsA(ptr, ptr)
//= i32 DestroyAcceleratorTable(i64) => 1
//= i32 TranslateAcceleratorW(i64, i64, ptr)
//= i32 TranslateAcceleratorA(i64, i64, ptr) = w_TranslateAcceleratorW
//= i32 GetOpenFileNameW(ptr)
//= i32 GetSaveFileNameW(ptr)
//= i32 CommDlgExtendedError() => 0
//= i32 GetFileTitleW(ptr, ptr, i16)
//= i32 ChooseColorW(ptr)
//= i32 ChooseFontW(ptr) => 0
//= i32 PrintDlgW(ptr) => 0
//= i32 PageSetupDlgW(ptr) => 0
//= i64 FindTextW(ptr) => 0
//= i64 ReplaceTextW(ptr) => 0
//= void InitCommonControls() => 0
//= ptr ImageList_Create(i32, i32, i32, i32, i32) => 1
//= i32 ImageList_Destroy(ptr) => 1
//= i32 ImageList_ReplaceIcon(ptr, i32, i64) => 0
//= i32 ImageList_AddMasked(ptr, i64, i32) => 0
//= i32 ImageList_GetImageCount(ptr) => 0
//= ptr ImageList_LoadImageW(ptr, ptr, i32, i32, i32, i32, i32) => 1
//= i64 CreateStatusWindowW(i32, ptr, i64, i32)
//= i32 SetDlgItemTextA(i64, i32, ptr)
//= i32 GetDlgItemTextA(i64, i32, ptr, i32)
//= i64 CreateDialogIndirectParamA(ptr, ptr, i64, i64, i64) = w_CreateDialogIndirectParamW
//= i64 DialogBoxIndirectParamA(ptr, ptr, i64, i64, i64) = w_DialogBoxIndirectParamW
//= i32 IsDialogMessageA(i64, ptr) = w_IsDialogMessageW
//= i32 ImageList_Add(ptr, i64, i64) => 0
//= i32 ImageList_LoadImageA(ptr, ptr, i32, i32, i32, i32, i32) => 1

#include "windows_api.h"

enum {
    WM_CREATE = 1, WM_DESTROY = 2, WM_SIZE = 5, WM_SETFOCUS = 7, WM_ENABLE = 10, WM_SETTEXT = 12, WM_GETTEXT, WM_GETTEXTLENGTH,
    WM_CLOSE = 0x10, WM_SETFONT = 0x30, WM_GETFONT, WM_GETDLGCODE = 0x87, WM_KEYDOWN = 0x100, WM_SYSKEYDOWN = 0x104,
    WM_INITDIALOG = 0x110, WM_COMMAND, WM_CUT = 0x300, WM_COPY, WM_PASTE, WM_CLEAR, WM_UNDO,
};

typedef int64_t (*host_proc)(uint64_t, uint32_t, uint64_t, int64_t);
void w_host_class(const char *name, host_proc proc, int extra, uint64_t background);
void *w_control_view(uint64_t h);
void w_set_control_view(uint64_t h, NSView *v);
void w_refresh(uint64_t h);
uint64_t w_child_of(uint64_t h, int id);
int w_children_of(uint64_t h, uint64_t *to, int room);
uint32_t w_style_of(uint64_t h);
int w_quitting(void);

extern int64_t w_DefWindowProcW(uint64_t, uint32_t, uint64_t, int64_t);
extern int64_t w_SendMessageW(uint64_t, uint32_t, uint64_t, int64_t);
extern int w_PostMessageW(uint64_t, uint32_t, uint64_t, int64_t);
extern uint64_t w_CreateWindowExW(uint32_t, const utf16 *, const utf16 *, uint32_t, int, int, int, int, uint64_t, uint64_t, void *, uint64_t);
extern int w_DestroyWindow(uint64_t), w_ShowWindow(uint64_t, int), w_EnableWindow(uint64_t, int), w_IsWindow(uint64_t);
extern int w_IsWindowVisible(uint64_t), w_IsWindowEnabled(uint64_t), w_GetClientRect(uint64_t, rect *), w_GetWindowRect(uint64_t, rect *);
extern int w_SetWindowPos(uint64_t, uint64_t, int, int, int, int, uint32_t), w_AdjustWindowRectEx(rect *, uint32_t, int, uint32_t);
extern int w_GetWindowTextW(uint64_t, utf16 *, int), w_SetWindowTextW(uint64_t, const utf16 *);
extern int64_t w_SetWindowLongPtrW(uint64_t, int, int64_t), w_GetWindowLongPtrW(uint64_t, int);
extern uint64_t w_GetParent(uint64_t), w_SetFocus(uint64_t), w_GetFocus(void), w_IsChild(uint64_t, uint64_t);
extern int16_t w_GetKeyState(int);
extern int w_GetMessageW(void *, uint64_t, uint32_t, uint32_t), w_TranslateMessage(const void *);
extern int64_t w_DispatchMessageW(const void *);
extern void w_PostQuitMessage(int);
extern uint64_t w_CreatePopupMenu(void);
extern int w_AppendMenuW(uint64_t, uint32_t, uint64_t, const utf16 *);
extern uint64_t w_GetForegroundWindow(void);

static NSString *string_of(const utf16 *s) { return s ? [NSString stringWithCharacters:s length:bl_wcslen(s)] : @""; }
// Without the `&` that marks a letter.
static NSString *label_of(const utf16 *s) {
    NSString *t = string_of(s);
    t = [t stringByReplacingOccurrencesOfString:@"&&" withString:@"\1"];
    t = [t stringByReplacingOccurrencesOfString:@"&" withString:@""];
    return [t stringByReplacingOccurrencesOfString:@"\1" withString:@"&"];
}
static int give_text(NSString *s, utf16 *to, int room) {
    if (!to || room < 1) return 0;
    int n = MIN((int)s.length, room - 1);
    [s getCharacters:to range:NSMakeRange(0, n)];
    to[n] = 0;
    return n;
}
static void notify(uint64_t h, int code) {
    uint64_t parent = w_GetParent(h);
    int id = (int)w_GetWindowLongPtrW(h, -12);
    if (parent) w_SendMessageW(parent, WM_COMMAND, (id & 0xffff) | code << 16, h);
}

// ---- Views -----------------------------------------------------------------

// What a view reports, it reports for its window.
@interface LiftedControl : NSObject <NSTextFieldDelegate, NSTextViewDelegate, NSTableViewDataSource, NSTableViewDelegate, NSComboBoxDelegate> {
@public
    uint64_t window;
    NSMutableArray *items;
    NSMutableArray *data;
    bool quiet, modified;
}
@end
@implementation LiftedControl
- (instancetype)init {
    if ((self = [super init])) items = [NSMutableArray new], data = [NSMutableArray new];
    return self;
}
- (void)press:(id)sender { notify(window, 0); }
- (void)choose:(id)sender { if (!quiet) notify(window, 1); }
- (void)double_:(id)sender { notify(window, 2); }
- (void)changed {
    modified = true;
    if (!quiet) notify(window, 0x300);
}
- (void)controlTextDidChange:(NSNotification *)n { [self changed]; }
- (void)textDidChange:(NSNotification *)n { [self changed]; }
- (void)comboBoxSelectionDidChange:(NSNotification *)n { if (!quiet) notify(window, 1); }
- (NSInteger)numberOfRowsInTableView:(NSTableView *)t { return items.count; }
- (id)tableView:(NSTableView *)t objectValueForTableColumn:(NSTableColumn *)c row:(NSInteger)row { return items[row]; }
- (void)tableViewSelectionDidChange:(NSNotification *)n { if (!quiet) notify(window, 1); }
@end

struct control { LiftedControl *target; int kind; };
enum { BUTTON = 1, EDIT, STATIC, LIST, COMBO };

static struct control *control_of(uint64_t h) { return (struct control *)w_GetWindowLongPtrW(h, 0); }

static NSView *make_view(uint64_t h, int kind, LiftedControl *target) {
    uint32_t style = w_style_of(h);
    utf16 text[1024] = {0};
    w_DefWindowProcW(h, WM_GETTEXT, 1024, (int64_t)text);
    NSRect r = NSMakeRect(0, 0, 100, 24);
    if (kind == BUTTON) {
        int type = style & 15;
        if (type == 7) {
            NSBox *box = [[[NSBox alloc] initWithFrame:r] autorelease];
            box.title = label_of(text);
            return box;
        }
        NSButton *b = [[[NSButton alloc] initWithFrame:r] autorelease];
        b.title = label_of(text);
        b.target = target;
        b.action = @selector(press:);
        bool check = type == 2 || type == 3 || type == 5 || type == 6, radio = type == 4 || type == 9;
        [b setButtonType:check ? NSButtonTypeSwitch : radio ? NSButtonTypeRadio : NSButtonTypeMomentaryPushIn];
        if (type == 5 || type == 6) b.allowsMixedState = YES;
        if (!check && !radio) b.bezelStyle = NSBezelStyleFlexiblePush;
        if (type == 1) b.keyEquivalent = @"\r";
        return b;
    }
    if (kind == STATIC) {
        NSTextField *f = [NSTextField wrappingLabelWithString:label_of(text)];
        f.selectable = NO;
        f.alignment = (style & 31) == 1 ? NSTextAlignmentCenter : (style & 31) == 2 ? NSTextAlignmentRight : NSTextAlignmentLeft;
        f.font = [NSFont systemFontOfSize:12];
        // Icons and pictures have no text to show.
        if ((style & 31) == 3 || (style & 31) == 14) f.stringValue = @"";
        return f;
    }
    if (kind == EDIT && style & 4) {
        NSScrollView *scroll = [NSTextView scrollableTextView];
        NSTextView *t = scroll.documentView;
        t.delegate = target;
        t.string = string_of(text);
        t.editable = !(style & 0x800);
        t.richText = NO;
        t.allowsUndo = YES;
        t.automaticQuoteSubstitutionEnabled = NO;
        t.automaticDashSubstitutionEnabled = NO;
        t.automaticTextReplacementEnabled = NO;
        t.font = [NSFont monospacedSystemFontOfSize:12 weight:NSFontWeightRegular];
        scroll.hasVerticalScroller = YES;
        return scroll;
    }
    if (kind == EDIT) {
        NSTextField *f = style & 0x20 ? [[[NSSecureTextField alloc] initWithFrame:r] autorelease] : [[[NSTextField alloc] initWithFrame:r] autorelease];
        f.stringValue = string_of(text);
        f.delegate = target;
        f.editable = !(style & 0x800);
        f.font = [NSFont systemFontOfSize:12];
        f.usesSingleLineMode = YES;
        f.cell.scrollable = YES;
        return f;
    }
    if (kind == LIST) {
        NSScrollView *scroll = [[[NSScrollView alloc] initWithFrame:r] autorelease];
        NSTableView *t = [[[NSTableView alloc] initWithFrame:r] autorelease];
        NSTableColumn *c = [[[NSTableColumn alloc] initWithIdentifier:@"item"] autorelease];
        c.editable = NO;
        c.width = 1000;
        [t addTableColumn:c];
        t.headerView = nil;
        t.dataSource = target;
        t.delegate = target;
        t.target = target;
        t.doubleAction = @selector(double_:);
        scroll.documentView = t;
        scroll.hasVerticalScroller = YES;
        scroll.borderType = NSBezelBorder;
        return scroll;
    }
    if ((style & 3) == 3) {
        NSPopUpButton *p = [[[NSPopUpButton alloc] initWithFrame:r pullsDown:NO] autorelease];
        p.target = target;
        p.action = @selector(choose:);
        return p;
    }
    NSComboBox *c = [[[NSComboBox alloc] initWithFrame:r] autorelease];
    c.delegate = target;
    return c;
}
// The view that takes the messages: the one inside a scroller.
static id inner(uint64_t h) {
    NSView *v = w_control_view(h);
    return [v isKindOfClass:NSScrollView.class] ? ((NSScrollView *)v).documentView : v;
}
static NSString *text_of(uint64_t h) {
    id v = inner(h);
    if ([v isKindOfClass:NSTextView.class]) {
        // Lines end as those of Windows.
        return [((NSTextView *)v).string stringByReplacingOccurrencesOfString:@"\n" withString:@"\r\n"];
    }
    if ([v isKindOfClass:NSPopUpButton.class]) return ((NSPopUpButton *)v).titleOfSelectedItem ?: @"";
    if ([v isKindOfClass:NSTextField.class]) return ((NSTextField *)v).stringValue;
    return nil;
}

// ---- Lists -----------------------------------------------------------------

static void reload(uint64_t h) {
    struct control *c = control_of(h);
    id v = inner(h);
    c->target->quiet = true;
    if ([v isKindOfClass:NSTableView.class]) [v reloadData];
    else if ([v isKindOfClass:NSPopUpButton.class]) {
        NSPopUpButton *p = v;
        NSInteger chosen = p.indexOfSelectedItem;
        [p removeAllItems];
        for (NSString *s in c->target->items) {
            // Items with the same title are all kept.
            [p.menu addItemWithTitle:s action:nil keyEquivalent:@""];
        }
        [p selectItemAtIndex:chosen < (NSInteger)c->target->items.count ? chosen : -1];
    } else if ([v isKindOfClass:NSComboBox.class]) {
        [v removeAllItems];
        [v addItemsWithObjectValues:c->target->items];
    }
    c->target->quiet = false;
}
static NSInteger selected(uint64_t h) {
    id v = inner(h);
    if ([v isKindOfClass:NSTableView.class]) return ((NSTableView *)v).selectedRow;
    if ([v isKindOfClass:NSPopUpButton.class]) return ((NSPopUpButton *)v).indexOfSelectedItem;
    return ((NSComboBox *)v).indexOfSelectedItem;
}
static void select_row(uint64_t h, NSInteger row) {
    struct control *c = control_of(h);
    id v = inner(h);
    c->target->quiet = true;
    bool there = row >= 0 && row < (NSInteger)c->target->items.count;
    if ([v isKindOfClass:NSTableView.class]) {
        if (there) [v selectRowIndexes:[NSIndexSet indexSetWithIndex:row] byExtendingSelection:NO], [v scrollRowToVisible:row];
        else [v deselectAll:nil];
    } else if ([v isKindOfClass:NSPopUpButton.class]) {
        [v selectItemAtIndex:there ? row : -1];
    } else if (there) {
        [v selectItemAtIndex:row];
        [v setStringValue:c->target->items[row]];
    }
    c->target->quiet = false;
}
static NSInteger find_item(LiftedControl *t, const utf16 *text, bool whole) {
    NSString *s = string_of(text);
    for (NSUInteger i = 0; i < t->items.count; i++) {
        NSString *item = t->items[i];
        if (whole ? ![item caseInsensitiveCompare:s] : [item.lowercaseString hasPrefix:s.lowercaseString]) return i;
    }
    return -1;
}
// The messages of both kinds of list, told apart by the first one.
static bool list_message(uint64_t h, int op, uint64_t a, int64_t b, int64_t *result) {
    LiftedControl *t = control_of(h)->target;
    NSInteger n = t->items.count;
    switch (op) {
    case 'a': case 'i': {
        NSInteger at = op == 'i' && (int)a >= 0 && (int)a <= n ? (NSInteger)a : n;
        NSString *s = string_of((const utf16 *)b);
        // Lists that are kept in order.
        if (op == 'a' && w_style_of(h) & (control_of(h)->kind == LIST ? 2 : 0x100))
            for (at = 0; at < n && [t->items[at] localizedCaseInsensitiveCompare:s] <= 0; at++) {}
        [t->items insertObject:s atIndex:at];
        [t->data insertObject:@0 atIndex:at];
        reload(h);
        *result = at;
        return true;
    }
    case 'd':
        *result = -1;
        if ((NSInteger)a < n) {
            [t->items removeObjectAtIndex:a];
            [t->data removeObjectAtIndex:a];
            reload(h);
            *result = n - 1;
        }
        return true;
    case 'r':
        [t->items removeAllObjects];
        [t->data removeAllObjects];
        reload(h);
        *result = 0;
        return true;
    case 'c': *result = n; return true;
    case 'S': select_row(h, (int)a); *result = (int)a < n ? (int)a : -1; return true;
    case 'G': *result = selected(h); return true;
    case 't': *result = (NSInteger)a < n ? give_text(t->items[a], (utf16 *)b, (int)[t->items[a] length] + 1) : -1; return true;
    case 'l': *result = (NSInteger)a < n ? (int64_t)[t->items[a] length] : -1; return true;
    case 'w': *result = (NSInteger)a < n ? 0 : -1; if ((NSInteger)a < n) t->data[a] = @(b); return true;
    case 'g': *result = (NSInteger)a < n ? [t->data[a] longLongValue] : -1; return true;
    case 'f': case 'F': *result = find_item(t, (const utf16 *)b, op == 'F'); return true;
    case 's':
        *result = find_item(t, (const utf16 *)b, false);
        if (*result >= 0) select_row(h, *result);
        return true;
    }
    return false;
}

// ---- The procedure of all of them ------------------------------------------

static int64_t control_proc(int kind, uint64_t h, uint32_t m, uint64_t a, int64_t b) {
    struct control *c = control_of(h);
    @autoreleasepool {
        switch (m) {
        case WM_CREATE: {
            c = calloc(1, sizeof *c);
            c->kind = kind, c->target = [LiftedControl new], c->target->window = h;
            w_SetWindowLongPtrW(h, 0, (int64_t)c);
            w_set_control_view(h, make_view(h, kind, c->target));
            return 0;
        }
        case WM_DESTROY:
            if (c) {
                id v = inner(h);
                if ([v respondsToSelector:@selector(setDelegate:)]) [v setDelegate:nil];
                [c->target release];
                free(c);
                w_SetWindowLongPtrW(h, 0, 0);
            }
            return 0;
        }
        if (!c) return w_DefWindowProcW(h, m, a, b);
        id v = inner(h);
        int64_t result = 0;
        switch (m) {
        case WM_SETTEXT: {
            w_DefWindowProcW(h, m, a, b);
            const utf16 *s = (const utf16 *)b;
            c->target->quiet = true;
            if ([v isKindOfClass:NSTextView.class]) ((NSTextView *)v).string = [string_of(s) stringByReplacingOccurrencesOfString:@"\r\n" withString:@"\n"];
            else if ([v isKindOfClass:NSButton.class] && ![v isKindOfClass:NSPopUpButton.class]) ((NSButton *)v).title = label_of(s);
            else if ([v isKindOfClass:NSBox.class]) ((NSBox *)v).title = label_of(s);
            else if ([v isKindOfClass:NSTextField.class]) ((NSTextField *)v).stringValue = kind == STATIC ? label_of(s) : string_of(s);
            c->target->quiet = false;
            // Edit controls report this too.
            if (kind == EDIT) notify(h, 0x300);
            return 1;
        }
        case WM_GETTEXT:
            if (text_of(h)) return give_text(text_of(h), (utf16 *)b, (int)a);
            break;
        case WM_GETTEXTLENGTH:
            if (text_of(h)) return text_of(h).length;
            break;
        case WM_ENABLE:
            if ([v respondsToSelector:@selector(setEnabled:)]) [v setEnabled:a != 0];
            return 0;
        case WM_SETFOCUS:
            [[v window] makeFirstResponder:v];
            return 0;
        case WM_CUT: [NSApp sendAction:@selector(cut:) to:v from:nil]; return 0;
        case WM_COPY: [NSApp sendAction:@selector(copy:) to:v from:nil]; return 0;
        case WM_PASTE: [NSApp sendAction:@selector(paste:) to:v from:nil]; return 0;
        case WM_CLEAR: [NSApp sendAction:@selector(delete:) to:v from:nil]; return 0;
        case WM_UNDO: [[v undoManager] undo]; return 1;
        }
        if (kind == BUTTON && [v isKindOfClass:NSButton.class]) {
            if (m == 0xf0) return [v state] == NSControlStateValueMixed ? 2 : [v state] == NSControlStateValueOn;
            if (m == 0xf1) return [v setState:a == 2 ? NSControlStateValueMixed : a ? NSControlStateValueOn : NSControlStateValueOff], 0;
            if (m == 0xf5) return notify(h, 0), 0;
        }
        if (kind == STATIC && (m == 0x172 || m == 0x170)) return 0;
        if (kind == EDIT) {
            NSTextView *t = [v isKindOfClass:NSTextView.class] ? v : (NSTextView *)[[v window] fieldEditor:NO forObject:v];
            NSString *all = text_of(h);
            switch (m) {
            case 0xb1: {
                NSUInteger n = ((NSString *)(t ? t.string : @"")).length;
                NSUInteger from = MIN((NSUInteger)(int)a, n), to = (int)b < 0 ? n : MIN((NSUInteger)b, n);
                if ((int)a >= 0) [t setSelectedRange:NSMakeRange(MIN(from, to), from > to ? from - to : to - from)];
                return 0;
            }
            case 0xb0: {
                NSRange s = t ? t.selectedRange : NSMakeRange(all.length, 0);
                if (a) *(uint32_t *)a = (uint32_t)s.location;
                if (b) *(uint32_t *)b = (uint32_t)NSMaxRange(s);
                return MIN(s.location, 0xffff) | MIN(NSMaxRange(s), 0xffff) << 16;
            }
            case 0xc2:
                [t insertText:string_of((const utf16 *)b) replacementRange:t.selectedRange];
                return 0;
            case 0xcf:
                [v setEditable:!a];
                return 1;
            case 0xb8: return c->target->modified;
            case 0xb9: c->target->modified = a != 0; return 0;
            case 0xba: return [all componentsSeparatedByString:@"\n"].count;
            case 0xc5: case 0xd3: case 0x1501: return 0;
            }
        }
        if (kind == LIST) {
            static const char ops[] = {[0x180 - 0x180] = 'a', [1] = 'i', [2] = 'd', [4] = 'r', [6] = 'S', [8] = 'G', [9] = 't', [10] = 'l',
                                       [11] = 'c', [12] = 's', [15] = 'f', [0x19] = 'g', [0x1a] = 'w', [0x22] = 'F'};
            if (m >= 0x180 && m - 0x180 < sizeof ops && ops[m - 0x180] && list_message(h, ops[m - 0x180], a, b, &result)) return result;
        }
        if (kind == COMBO) {
            static const char ops[] = {[0x143 - 0x140] = 'a', [0x144 - 0x140] = 'd', [0x146 - 0x140] = 'c', [0x147 - 0x140] = 'G',
                                       [0x148 - 0x140] = 't', [0x149 - 0x140] = 'l', [0x14a - 0x140] = 'i', [0x14b - 0x140] = 'r',
                                       [0x14c - 0x140] = 'f', [0x14d - 0x140] = 's', [0x14e - 0x140] = 'S', [0x150 - 0x140] = 'g',
                                       [0x151 - 0x140] = 'w', [0x158 - 0x140] = 'F'};
            if (m >= 0x140 && m - 0x140 < sizeof ops && ops[m - 0x140] && list_message(h, ops[m - 0x140], a, b, &result)) return result;
        }
    }
    return w_DefWindowProcW(h, m, a, b);
}
#define PROC(name, kind) static int64_t name(uint64_t h, uint32_t m, uint64_t a, int64_t b) { return control_proc(kind, h, m, a, b); }
PROC(button_proc, BUTTON)
PROC(edit_proc, EDIT)
PROC(static_proc, STATIC)
PROC(list_proc, LIST)
PROC(combo_proc, COMBO)

// ---- Dialogs ---------------------------------------------------------------

// The first three numbers of a dialog's own space are its result, its
// procedure and what the program keeps there.
struct dialog { bool ended; int64_t result; int base_x, base_y; };
static struct dialog *dialog_of(uint64_t h) { return (struct dialog *)w_GetWindowLongPtrW(h, 24); }

int64_t w_DefDlgProcW(uint64_t h, uint32_t m, uint64_t a, int64_t b) {
    uint64_t proc = w_GetWindowLongPtrW(h, 8);
    if (proc) {
        w_SetWindowLongPtrW(h, 0, 0);
        int64_t handled = call(proc, h, m, a, b) & 0xffffffff;
        if (!w_IsWindow(h)) return 0;
        if (m == WM_INITDIALOG) return handled;
        if (handled) return w_GetWindowLongPtrW(h, 0);
    }
    if (m == WM_CLOSE) {
        w_PostMessageW(h, WM_COMMAND, 2, w_child_of(h, 2));
        return 0;
    }
    if (m == WM_DESTROY) {
        free(dialog_of(h));
        w_SetWindowLongPtrW(h, 24, 0);
    }
    return w_DefWindowProcW(h, m, a, b);
}

void w_standard_classes(void) {
    static bool done;
    if (done) return;
    done = true;
    w_host_class("Button", button_proc, 8, 0);
    w_host_class("Edit", edit_proc, 8, 6);
    w_host_class("Static", static_proc, 8, 0);
    w_host_class("ListBox", list_proc, 8, 6);
    w_host_class("ComboBox", combo_proc, 8, 0);
    w_host_class("RichEdit20W", edit_proc, 8, 6);
    w_host_class("RICHEDIT50W", edit_proc, 8, 6);
    w_host_class("#32770", w_DefDlgProcW, 48, 16);
    // Ones that are not drawn yet take their place and no more.
    static const char *const empty[] = {"SysListView32", "SysTreeView32", "SysTabControl32", "SysHeader32", "SysLink", "ScrollBar",
                                        "msctls_statusbar32", "msctls_progress32", "msctls_trackbar32", "msctls_updown32",
                                        "ToolbarWindow32", "ReBarWindow32", "tooltips_class32", "SysDateTimePick32", "ComboBoxEx32"};
    for (size_t i = 0; i < sizeof empty / sizeof *empty; i++) w_host_class(empty[i], w_DefWindowProcW, 8, 16);
}

// A template is read a piece at a time.
struct reader { const uint8_t *start, *at; };
static uint16_t read16(struct reader *r) { uint16_t v; memcpy(&v, r->at, 2); r->at += 2; return v; }
static uint32_t read32(struct reader *r) { uint32_t v; memcpy(&v, r->at, 4); r->at += 4; return v; }
static void align(struct reader *r) { r->at = r->start + ((r->at - r->start + 3) & ~3); }
// A number after 0xffff, or text.
static const utf16 *read_name(struct reader *r) {
    const utf16 *s = (const utf16 *)r->at;
    if (*s == 0xffff) {
        r->at += 4;
        return (const utf16 *)(uintptr_t)s[1];
    }
    r->at += (bl_wcslen(s) + 1) * 2;
    return *s ? s : NULL;
}

static uint64_t build(void *instance, const uint8_t *template, uint64_t owner, uint64_t proc, int64_t parameter) {
    w_standard_classes();
    struct reader r = {template, template};
    bool extended = *(const uint32_t *)template == 0xffff0001;
    uint32_t style, ex;
    if (extended) read32(&r), read32(&r), ex = read32(&r), style = read32(&r);
    else style = read32(&r), ex = read32(&r);
    int count = read16(&r), x = (int16_t)read16(&r), y = (int16_t)read16(&r), width = (int16_t)read16(&r), height = (int16_t)read16(&r);
    read_name(&r);
    const utf16 *class = read_name(&r);
    const utf16 *title = (const utf16 *)r.at;
    r.at += (bl_wcslen(title) + 1) * 2;
    int points = 8;
    if (style & 0x40) {
        points = read16(&r);
        if (extended) read16(&r), read16(&r);
        r.at += (bl_wcslen((const utf16 *)r.at) + 1) * 2;
    }
    // Dialog units are quarters and eighths of the size of a character.
    double k = screen_scale();
    int base_x = (int)((points > 8 ? 7 : 6) * k + 0.5), base_y = (int)((points > 8 ? 15 : 13) * k + 0.5);
#define X(v) ((v) * base_x / 4)
#define Y(v) ((v) * base_y / 8)
    static const utf16 dialog_class[] = {'#', '3', '2', '7', '7', '0', 0};
    bool child = style & 0x40000000;
    rect frame = {0, 0, X(width), Y(height)};
    if (!child) w_AdjustWindowRectEx(&frame, style | 0xc00000, 0, ex);
    int left = child ? X(x) : INT32_MIN, top = child ? Y(y) : INT32_MIN;
    uint64_t h = w_CreateWindowExW(ex, class ? class : dialog_class, title, style & ~0x10000000, left, top,
                                   frame.right - frame.left, frame.bottom - frame.top, owner, 0, instance, 0);
    if (!h) return 0;
    struct dialog *d = calloc(1, sizeof *d);
    d->base_x = base_x, d->base_y = base_y;
    w_SetWindowLongPtrW(h, 8, proc);
    w_SetWindowLongPtrW(h, 24, (int64_t)d);
    uint64_t first = 0;
    for (int i = 0; i < count; i++) {
        align(&r);
        uint32_t s, e, id;
        if (extended) read32(&r), e = read32(&r), s = read32(&r);
        else s = read32(&r), e = read32(&r);
        int cx = (int16_t)read16(&r), cy = (int16_t)read16(&r), cw = (int16_t)read16(&r), ch = (int16_t)read16(&r);
        id = extended ? read32(&r) : read16(&r);
        const utf16 *cls = read_name(&r), *text = read_name(&r);
        r.at += read16(&r);
        static const char *const known[] = {"Button", "Edit", "Static", "ListBox", "ScrollBar", "ComboBox"};
        utf16 *named = 0;
        if ((uintptr_t)cls >= 0x80 && (uintptr_t)cls <= 0x85) cls = named = bl_widen(known[(uintptr_t)cls - 0x80]);
        // The height of a combo box in a template is that of its open list.
        if (cls && named && named[0] == 'C') ch = 14;
        uint64_t c = w_CreateWindowExW(e, cls, (uintptr_t)text >> 16 ? text : NULL, s | 0x40000000, X(cx), Y(cy), X(cw), Y(ch), h, id, instance, 0);
        free(named);
        if (c && !first && s & 0x10000 && s & 0x10000000) first = c;
    }
#undef X
#undef Y
    if (w_DefDlgProcW(h, WM_INITDIALOG, first, parameter) && w_IsWindow(h) && first) w_SetFocus(first);
    if (!w_IsWindow(h)) return 0;
    if (style & 0x10000000) w_ShowWindow(h, 5);
    w_refresh(h);
    return h;
}
static const uint8_t *template_of(void *module, int type, const utf16 *name) {
    void *found = w_FindResourceExW(module, (const utf16 *)(uintptr_t)type, name, 0);
    return found ? w_LoadResource(module, found) : NULL;
}
uint64_t w_CreateDialogIndirectParamW(void *module, const uint8_t *template, uint64_t owner, uint64_t proc, int64_t parameter) {
    return template ? build(module, template, owner, proc, parameter) : 0;
}
uint64_t w_CreateDialogParamW(void *module, const utf16 *name, uint64_t owner, uint64_t proc, int64_t parameter) {
    return w_CreateDialogIndirectParamW(module, template_of(module, 5, name), owner, proc, parameter);
}
int w_IsDialogMessageW(uint64_t h, void *message);
int64_t w_DialogBoxIndirectParamW(void *module, const uint8_t *template, uint64_t owner, uint64_t proc, int64_t parameter) {
    if (!template) return -1;
    bool was = owner && w_IsWindowEnabled(owner);
    if (was) w_EnableWindow(owner, 0);
    uint64_t h = build(module, template, owner, proc, parameter);
    int64_t result = -1;
    if (h) {
        struct dialog *d = dialog_of(h);
        if (d && !d->ended) w_ShowWindow(h, 5);
        uint8_t message[48];
        while (w_IsWindow(h) && (d = dialog_of(h)) && !d->ended) {
            if (!w_GetMessageW(message, 0, 0, 0)) {
                w_PostQuitMessage(0);
                break;
            }
            if (!w_IsDialogMessageW(h, message)) {
                w_TranslateMessage(message);
                w_DispatchMessageW(message);
            }
        }
        if (w_IsWindow(h)) {
            result = (d = dialog_of(h)) ? d->result : 0;
            w_DestroyWindow(h);
        }
    }
    if (was) w_EnableWindow(owner, 1);
    return result;
}
int64_t w_DialogBoxParamW(void *module, const utf16 *name, uint64_t owner, uint64_t proc, int64_t parameter) {
    return w_DialogBoxIndirectParamW(module, template_of(module, 5, name), owner, proc, parameter);
}
static utf16 *wide_or_number(const char *s) { return (uintptr_t)s >> 16 ? bl_widen(s) : (utf16 *)s; }
uint64_t w_CreateDialogParamA(void *module, const char *name, uint64_t owner, uint64_t proc, int64_t parameter) {
    utf16 *n = wide_or_number(name);
    uint64_t r = w_CreateDialogParamW(module, n, owner, proc, parameter);
    if ((uintptr_t)name >> 16) free(n);
    return r;
}
int64_t w_DialogBoxParamA(void *module, const char *name, uint64_t owner, uint64_t proc, int64_t parameter) {
    utf16 *n = wide_or_number(name);
    int64_t r = w_DialogBoxParamW(module, n, owner, proc, parameter);
    if ((uintptr_t)name >> 16) free(n);
    return r;
}
int w_EndDialog(uint64_t h, int64_t result) {
    struct dialog *d = dialog_of(h);
    if (!d) return 0;
    d->ended = true, d->result = result;
    w_ShowWindow(h, 0);
    // Wake the loop.
    w_PostMessageW(h, 0, 0, 0);
    return 1;
}

uint64_t w_GetDlgItem(uint64_t h, int id) { return w_child_of(h, id); }
int w_GetDlgCtrlID(uint64_t h) { return (int)w_GetWindowLongPtrW(h, -12); }
uint64_t w_GetNextDlgTabItem(uint64_t h, uint64_t from, int backwards) {
    uint64_t all[512];
    int n = w_children_of(h, all, 512), at = -1;
    for (int i = 0; i < n; i++)
        if (all[i] == from) at = i;
    for (int step = 1; step <= n; step++) {
        uint64_t c = all[((at + (backwards ? -step : step)) % n + n) % n];
        if (w_style_of(c) & 0x10000 && w_IsWindowVisible(c) && w_IsWindowEnabled(c)) return c;
    }
    return 0;
}
int w_IsDialogMessageW(uint64_t h, void *message) {
    struct { uint64_t window; uint32_t message; uint64_t w, l; } *m = message;
    if (m->window != h && !w_IsChild(h, m->window)) return 0;
    if (m->message != WM_KEYDOWN) return 0;
    if (m->w == 9) {
        uint64_t next = w_GetNextDlgTabItem(h, w_GetFocus(), w_GetKeyState(16) < 0);
        if (next) w_SetFocus(next);
        return 1;
    }
    if (m->w == 13 || m->w == 27) {
        int id = m->w == 27 ? 2 : (int)(w_SendMessageW(h, 0x400, 0, 0) & 0xffff);
        if (m->w == 13 && !id) id = 1;
        w_SendMessageW(h, WM_COMMAND, id, w_child_of(h, id));
        return 1;
    }
    return 0;
}
int64_t w_SendDlgItemMessageW(uint64_t h, int id, uint32_t m, uint64_t a, int64_t b) {
    return w_SendMessageW(w_child_of(h, id), m, a, b);
}
int w_SetDlgItemTextW(uint64_t h, int id, const utf16 *s) { return w_child_of(h, id) && w_SetWindowTextW(w_child_of(h, id), s); }
int w_GetDlgItemTextW(uint64_t h, int id, utf16 *to, int room) {
    if (room > 0) to[0] = 0;
    return w_child_of(h, id) ? w_GetWindowTextW(w_child_of(h, id), to, room) : 0;
}
int w_SetDlgItemInt(uint64_t h, int id, uint32_t v, int has_sign) {
    char s[16];
    snprintf(s, sizeof s, has_sign ? "%d" : "%u", v);
    utf16 *w = bl_widen(s);
    int r = w_SetDlgItemTextW(h, id, w);
    free(w);
    return r;
}
uint32_t w_GetDlgItemInt(uint64_t h, int id, int *ok, int has_sign) {
    utf16 text[64] = {0};
    w_GetDlgItemTextW(h, id, text, 64);
    char *s = bl_narrow(text), *end = s;
    long long v = strtoll(s, &end, 10);
    bool good = end != s && !*end && (has_sign || v >= 0);
    free(s);
    if (ok) *ok = good;
    return good ? (uint32_t)v : 0;
}
int w_CheckDlgButton(uint64_t h, int id, uint32_t state) { return w_SendDlgItemMessageW(h, id, 0xf1, state, 0), 1; }
int w_CheckRadioButton(uint64_t h, int first, int last, int chosen) {
    for (int id = first; id <= last; id++) w_CheckDlgButton(h, id, id == chosen);
    return 1;
}
uint32_t w_IsDlgButtonChecked(uint64_t h, int id) { return (uint32_t)w_SendDlgItemMessageW(h, id, 0xf0, 0, 0); }
int w_MapDialogRect(uint64_t h, rect *r) {
    struct dialog *d = dialog_of(h);
    if (!d) return 0;
    *r = (rect){r->left * d->base_x / 4, r->top * d->base_y / 8, r->right * d->base_x / 4, r->bottom * d->base_y / 8};
    return 1;
}
uint64_t w_CreateStatusWindowW(int style, const utf16 *text, uint64_t parent, int id) {
    w_standard_classes();
    utf16 *class = bl_widen("msctls_statusbar32");
    uint64_t h = w_CreateWindowExW(0, class, text, style | 0x40000000, 0, 0, 0, 0, parent, id, 0, 0);
    free(class);
    return h;
}

// ---- Menus and accelerators ------------------------------------------------

static void read_menu(struct reader *r, uint64_t menu, bool extended) {
    for (;;) {
        uint32_t type = 0, state = 0, id = 0, flags;
        bool popup, last;
        const utf16 *text;
        if (extended) {
            align(r);
            type = read32(r), state = read32(r), id = read32(r);
            flags = read16(r);
            popup = flags & 1, last = flags & 0x80;
            text = (const utf16 *)r->at;
            r->at += (bl_wcslen(text) + 1) * 2;
            align(r);
            if (popup) read32(r);
        } else {
            flags = read16(r);
            popup = flags & 0x10, last = flags & 0x80;
            if (!popup) id = read16(r);
            text = (const utf16 *)r->at;
            r->at += (bl_wcslen(text) + 1) * 2;
            state = flags & 0xb;
        }
        uint32_t how = state & 0xb;
        if (popup) {
            uint64_t sub = w_CreatePopupMenu();
            read_menu(r, sub, extended);
            w_AppendMenuW(menu, how | 0x10, sub, text);
        } else if (type & 0x800 || (!*text && !id)) {
            w_AppendMenuW(menu, 0x800, 0, 0);
        } else {
            w_AppendMenuW(menu, how, id, text);
        }
        if (last) return;
    }
}
uint64_t w_LoadMenuW(void *module, const utf16 *name) {
    const uint8_t *t = template_of(module, 4, name);
    if (!t) return 0;
    struct reader r = {t, t};
    bool extended = read16(&r) == 1;
    uint16_t offset = read16(&r);
    r.at += offset;
    uint64_t menu = w_CreatePopupMenu();
    read_menu(&r, menu, extended);
    return menu;
}
uint64_t w_LoadMenuA(void *module, const char *name) {
    utf16 *n = wide_or_number(name);
    uint64_t r = w_LoadMenuW(module, n);
    if ((uintptr_t)name >> 16) free(n);
    return r;
}
// The table itself is the handle. Each entry is how, the key, the command and
// a word of padding; the last has 0x80 set.
struct accelerator { uint16_t flags, key, command, padding; };
const struct accelerator *w_LoadAcceleratorsW(void *module, const utf16 *name) { return (const void *)template_of(module, 9, name); }
const struct accelerator *w_LoadAcceleratorsA(void *module, const char *name) {
    utf16 *n = wide_or_number(name);
    const struct accelerator *r = w_LoadAcceleratorsW(module, n);
    if ((uintptr_t)name >> 16) free(n);
    return r;
}
int w_TranslateAcceleratorW(uint64_t h, const struct accelerator *table, const void *message) {
    const struct { uint64_t window; uint32_t message; uint64_t w, l; } *m = message;
    if (!table || (m->message != WM_KEYDOWN && m->message != WM_SYSKEYDOWN && m->message != 0x102)) return 0;
    for (const struct accelerator *a = table;; a++) {
        bool virtual = a->flags & 1;
        bool keys = !virtual || (!!(a->flags & 4) == (w_GetKeyState(16) < 0) && !!(a->flags & 8) == (w_GetKeyState(17) < 0) &&
                                 !!(a->flags & 0x10) == (w_GetKeyState(18) < 0));
        if (keys && a->key == m->w && virtual == (m->message != 0x102)) {
            w_SendMessageW(h, WM_COMMAND, a->command | 1 << 16, 0);
            return 1;
        }
        if (a->flags & 0x80) return 0;
    }
}

// ---- Choosing files --------------------------------------------------------

struct filename {
    uint32_t size;
    uint64_t owner, instance;
    const utf16 *filter;
    utf16 *custom;
    uint32_t custom_room, filter_index;
    utf16 *file;
    uint32_t file_room;
    utf16 *title;
    uint32_t title_room;
    const utf16 *directory, *caption;
    uint32_t flags;
    uint16_t name_at, extension_at;
    const utf16 *extension;
};
static int chosen(struct filename *f, NSURL *url) {
    char *w = bl_windows_path(url.path.fileSystemRepresentation);
    int n = bl_give(w, f->file, f->file_room, true);
    free(w);
    if (n >= (int)f->file_room) return 0;
    f->name_at = f->extension_at = 0;
    for (int i = 0; f->file[i]; i++) {
        if (f->file[i] == '\\') f->name_at = i + 1, f->extension_at = 0;
        if (f->file[i] == '.') f->extension_at = i + 1;
    }
    if (f->title) give_text(url.lastPathComponent, f->title, f->title_room);
    return 1;
}
static void prepare(NSSavePanel *p, const struct filename *f) {
    if (f->caption) p.message = string_of(f->caption);
    if (f->directory) {
        char *d = unix_path(f->directory);
        p.directoryURL = [NSURL fileURLWithPath:@(d) isDirectory:YES];
        free(d);
    }
    p.showsHiddenFiles = NO;
    p.extensionHidden = NO;
}
static int run(NSSavePanel *p, struct filename *f) {
    bl_leave();
    NSModalResponse r = [p runModal];
    bl_enter();
    return r == NSModalResponseOK && chosen(f, p.URL);
}
int w_GetOpenFileNameW(struct filename *f) {
    @autoreleasepool {
        NSOpenPanel *p = NSOpenPanel.openPanel;
        prepare(p, f);
        return run(p, f);
    }
}
int w_GetSaveFileNameW(struct filename *f) {
    @autoreleasepool {
        NSSavePanel *p = NSSavePanel.savePanel;
        prepare(p, f);
        if (f->file && *f->file) p.nameFieldStringValue = string_of(f->file).lastPathComponent;
        return run(p, f);
    }
}
int w_GetFileTitleW(const utf16 *file, utf16 *to, uint16_t room) {
    const utf16 *name = file;
    for (const utf16 *s = file; *s; s++)
        if (*s == '\\' || *s == '/') name = s + 1;
    if (bl_wcslen(name) >= room) return (int)bl_wcslen(name) + 1;
    memcpy(to, name, (bl_wcslen(name) + 1) * 2);
    return 0;
}
struct colour { uint32_t size; uint64_t owner, instance; uint32_t result; uint32_t *custom; uint32_t flags; };
int w_ChooseColorW(struct colour *c) {
    @autoreleasepool {
        NSColorPanel *p = NSColorPanel.sharedColorPanel;
        p.showsAlpha = NO;
        p.color = [NSColor colorWithSRGBRed:(c->result & 255) / 255.0 green:(c->result >> 8 & 255) / 255.0 blue:(c->result >> 16 & 255) / 255.0 alpha:1];
        NSAlert *a = [[NSAlert new] autorelease];
        a.messageText = @"Choose a colour";
        NSColorWell *well = [[[NSColorWell alloc] initWithFrame:NSMakeRect(0, 0, 80, 40)] autorelease];
        well.color = p.color;
        a.accessoryView = well;
        [a addButtonWithTitle:@"OK"];
        [a addButtonWithTitle:@"Cancel"];
        bl_leave();
        NSModalResponse r = [a runModal];
        bl_enter();
        [p orderOut:nil];
        if (r != NSAlertFirstButtonReturn) return 0;
        NSColor *s = [well.color colorUsingColorSpace:NSColorSpace.sRGBColorSpace];
        c->result = (uint32_t)(s.redComponent * 255) | (uint32_t)(s.greenComponent * 255) << 8 | (uint32_t)(s.blueComponent * 255) << 16;
        return 1;
    }
}

// ---- As 32-bit programs have them too --------------------------------------

extern int w_GetWindowTextA(uint64_t, char *, int), w_SetWindowTextA(uint64_t, const char *);
int w_SetDlgItemTextA(uint64_t dialog, int id, const char *text) {
    uint64_t h = w_child_of(dialog, id);
    return h ? w_SetWindowTextA(h, text) : 0;
}
int w_GetDlgItemTextA(uint64_t dialog, int id, char *to, int room) {
    if (room > 0) *to = 0;
    uint64_t h = w_child_of(dialog, id);
    return h ? w_GetWindowTextA(h, to, room) : 0;
}
