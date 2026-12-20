//! Reads the foreground app of the desktop session.
//! Linux and macOS load their system libraries at runtime, so the binaries
//! cross-compile without SDKs and still start on machines without them.

const std = @import("std");
const builtin = @import("builtin");

pub const Sample = struct {
    process_name: []const u8,
    process_title: ?[]const u8,
};

pub const Sampler = switch (builtin.os.tag) {
    .windows => Win32,
    .linux => X11,
    .macos => Quartz,
    else => @compileError("unsupported OS"),
};

/// Process name from the foreground window's executable, title from the window text.
const Win32 = struct {
    const windows = std.os.windows;
    const DWORD = windows.DWORD;
    const HWND = *opaque {};
    const PROCESS_QUERY_LIMITED_INFORMATION = 0x1000;
    const PATH_CAPACITY = 1024;
    const TITLE_CAPACITY = 512;

    extern "user32" fn GetForegroundWindow() callconv(.winapi) ?HWND;
    extern "user32" fn GetWindowTextW(HWND, [*]u16, c_int) callconv(.winapi) c_int;
    extern "user32" fn GetWindowThreadProcessId(HWND, ?*DWORD) callconv(.winapi) DWORD;
    extern "kernel32" fn OpenProcess(DWORD, windows.BOOL, DWORD) callconv(.winapi) ?windows.HANDLE;
    extern "kernel32" fn QueryFullProcessImageNameW(windows.HANDLE, DWORD, [*]u16, *DWORD) callconv(.winapi) windows.BOOL;
    extern "kernel32" fn CloseHandle(windows.HANDLE) callconv(.winapi) windows.BOOL;

    pub fn init(_: std.Io) !Win32 {
        return .{};
    }

    pub fn deinit(_: *Win32) void {}

    /// `null` when there is no foreground window or its process cannot be
    /// inspected (some protected system processes).
    pub fn sample(_: *Win32, arena: std.mem.Allocator, with_title: bool) !?Sample {
        const window = GetForegroundWindow() orelse return null;
        var pid: DWORD = 0;
        _ = GetWindowThreadProcessId(window, &pid);
        if (pid == 0) return null;
        const process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, .FALSE, pid) orelse return null;
        defer _ = CloseHandle(process);

        var path: [PATH_CAPACITY]u16 = undefined;
        var path_len: DWORD = PATH_CAPACITY;
        if (!QueryFullProcessImageNameW(process, 0, &path, &path_len).toBool()) return null;
        const full = path[0..path_len];
        const start = if (std.mem.lastIndexOfScalar(u16, full, '\\')) |index| index + 1 else 0;
        const process_name = std.unicode.utf16LeToUtf8Alloc(arena, full[start..]) catch return null;

        var title: ?[]const u8 = null;
        if (with_title) {
            var text: [TITLE_CAPACITY]u16 = undefined;
            const len = GetWindowTextW(window, &text, TITLE_CAPACITY);
            if (len > 0) title = std.unicode.utf16LeToUtf8Alloc(arena, text[0..@intCast(len)]) catch null;
        }
        return .{ .process_name = process_name, .process_title = title };
    }
};

/// EWMH `_NET_ACTIVE_WINDOW` through libX11. Process name from `_NET_WM_PID`
/// (`/proc/<pid>/comm`), falling back to the `WM_CLASS` class.
const X11 = struct {
    const Display = opaque {};
    const Window = c_ulong;
    const Atom = c_ulong;
    const ANY_PROPERTY_TYPE: Atom = 0;
    const XA_CARDINAL: Atom = 6;
    const XA_STRING: Atom = 31;
    const PROPERTY_LENGTH = 1024;

    const XErrorHandler = *const fn (*Display, *anyopaque) callconv(.c) c_int;
    const XGetWindowPropertyFn = *const fn (*Display, Window, Atom, c_long, c_long, c_int, Atom, *Atom, *c_int, *c_ulong, *c_ulong, *?[*]u8) callconv(.c) c_int;

    io: std.Io,
    lib: std.DynLib,
    display: *Display,
    root: Window,
    get_property: XGetWindowPropertyFn,
    free: *const fn (?*anyopaque) callconv(.c) c_int,
    net_active_window: Atom,
    net_wm_name: Atom,
    net_wm_pid: Atom,
    utf8_string: Atom,
    wm_class: Atom,

    pub fn init(io: std.Io) !X11 {
        var lib = try std.DynLib.open("libX11.so.6");
        errdefer lib.close();
        const open_display = lib.lookup(*const fn (?[*:0]const u8) callconv(.c) ?*Display, "XOpenDisplay") orelse return error.MissingX11Symbol;
        const default_root = lib.lookup(*const fn (*Display) callconv(.c) Window, "XDefaultRootWindow") orelse return error.MissingX11Symbol;
        const intern_atom = lib.lookup(*const fn (*Display, [*:0]const u8, c_int) callconv(.c) Atom, "XInternAtom") orelse return error.MissingX11Symbol;
        const set_error_handler = lib.lookup(*const fn (?XErrorHandler) callconv(.c) ?XErrorHandler, "XSetErrorHandler") orelse return error.MissingX11Symbol;

        // Windows can close between two requests; the default handler would exit the process.
        _ = set_error_handler(ignoreXError);
        const display = open_display(null) orelse return error.NoX11Display;
        return .{
            .io = io,
            .lib = lib,
            .display = display,
            .root = default_root(display),
            .get_property = lib.lookup(XGetWindowPropertyFn, "XGetWindowProperty") orelse return error.MissingX11Symbol,
            .free = lib.lookup(*const fn (?*anyopaque) callconv(.c) c_int, "XFree") orelse return error.MissingX11Symbol,
            .net_active_window = intern_atom(display, "_NET_ACTIVE_WINDOW", 0),
            .net_wm_name = intern_atom(display, "_NET_WM_NAME", 0),
            .net_wm_pid = intern_atom(display, "_NET_WM_PID", 0),
            .utf8_string = intern_atom(display, "UTF8_STRING", 0),
            .wm_class = intern_atom(display, "WM_CLASS", 0),
        };
    }

    pub fn deinit(self: *X11) void {
        self.lib.close();
    }

    fn ignoreXError(_: *Display, _: *anyopaque) callconv(.c) c_int {
        return 0;
    }

    /// Copies a property into `arena`. Format-32 items arrive as C longs.
    fn property(self: *X11, arena: std.mem.Allocator, window: Window, name: Atom, kind: Atom) ?struct { data: []u8, format: c_int, items: usize } {
        var actual_type: Atom = 0;
        var format: c_int = 0;
        var items: c_ulong = 0;
        var remaining: c_ulong = 0;
        var data: ?[*]u8 = null;
        if (self.get_property(self.display, window, name, 0, PROPERTY_LENGTH, 0, kind, &actual_type, &format, &items, &remaining, &data) != 0) return null;
        const raw = data orelse return null;
        defer _ = self.free(raw);
        if (items == 0) return null;
        const unit: usize = switch (format) {
            8 => 1,
            16 => @sizeOf(c_short),
            32 => @sizeOf(c_long),
            else => return null,
        };
        const copy = arena.dupe(u8, raw[0 .. @as(usize, @intCast(items)) * unit]) catch return null;
        return .{ .data = copy, .format = format, .items = @intCast(items) };
    }

    fn cardinal(self: *X11, arena: std.mem.Allocator, window: Window, name: Atom, kind: Atom) ?c_ulong {
        const value = self.property(arena, window, name, kind) orelse return null;
        if (value.format != 32) return null;
        return std.mem.bytesToValue(c_ulong, value.data[0..@sizeOf(c_ulong)]);
    }

    pub fn sample(self: *X11, arena: std.mem.Allocator, with_title: bool) !?Sample {
        const window = self.cardinal(arena, self.root, self.net_active_window, ANY_PROPERTY_TYPE) orelse return null;
        if (window == 0) return null;

        const process_name = self.processName(arena, window) orelse return null;
        var title: ?[]const u8 = null;
        if (with_title) {
            if (self.property(arena, window, self.net_wm_name, self.utf8_string)) |value| {
                if (std.unicode.utf8ValidateSlice(value.data)) title = value.data;
            }
        }
        return .{ .process_name = process_name, .process_title = title };
    }

    fn processName(self: *X11, arena: std.mem.Allocator, window: Window) ?[]const u8 {
        if (self.cardinal(arena, window, self.net_wm_pid, XA_CARDINAL)) |pid| {
            const path = std.fmt.allocPrint(arena, "/proc/{d}/comm", .{pid}) catch return null;
            if (std.Io.Dir.cwd().readFileAlloc(self.io, path, arena, .limited(256))) |comm| {
                const name = std.mem.trim(u8, comm, " \n");
                if (name.len > 0) return name;
            } else |_| {}
        }
        // WM_CLASS holds "instance\0class\0"; the class names the application.
        const class = self.property(arena, window, self.wm_class, XA_STRING) orelse return null;
        var parts = std.mem.splitScalar(u8, class.data, 0);
        _ = parts.next();
        const name = parts.next() orelse return null;
        return if (name.len > 0 and std.unicode.utf8ValidateSlice(name)) name else null;
    }
};

/// The owner of the frontmost on-screen window (layer 0) from the Quartz
/// window list. Window titles need the Screen Recording permission, so macOS
/// reports the app name only.
const Quartz = struct {
    const CFTypeRef = *anyopaque;
    const LIST_ON_SCREEN_ONLY: u32 = 1 << 0;
    const LIST_EXCLUDE_DESKTOP_ELEMENTS: u32 = 1 << 4;
    const NULL_WINDOW_ID: u32 = 0;
    const NUMBER_SINT32: isize = 3;
    const STRING_ENCODING_UTF8: u32 = 0x0800_0100;
    const NAME_CAPACITY = 256;

    core_foundation: std.DynLib,
    core_graphics: std.DynLib,
    copy_window_info: *const fn (u32, u32) callconv(.c) ?CFTypeRef,
    array_count: *const fn (CFTypeRef) callconv(.c) isize,
    array_value: *const fn (CFTypeRef, isize) callconv(.c) ?CFTypeRef,
    dictionary_value: *const fn (CFTypeRef, CFTypeRef) callconv(.c) ?CFTypeRef,
    number_value: *const fn (CFTypeRef, isize, *anyopaque) callconv(.c) u8,
    string_value: *const fn (CFTypeRef, [*]u8, isize, u32) callconv(.c) u8,
    release: *const fn (CFTypeRef) callconv(.c) void,
    key_layer: CFTypeRef,
    key_owner_name: CFTypeRef,

    pub fn init(_: std.Io) !Quartz {
        var core_foundation = try std.DynLib.open("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation");
        errdefer core_foundation.close();
        var core_graphics = try std.DynLib.open("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics");
        errdefer core_graphics.close();
        return .{
            .core_foundation = core_foundation,
            .core_graphics = core_graphics,
            .copy_window_info = core_graphics.lookup(*const fn (u32, u32) callconv(.c) ?CFTypeRef, "CGWindowListCopyWindowInfo") orelse return error.MissingQuartzSymbol,
            .array_count = core_foundation.lookup(*const fn (CFTypeRef) callconv(.c) isize, "CFArrayGetCount") orelse return error.MissingQuartzSymbol,
            .array_value = core_foundation.lookup(*const fn (CFTypeRef, isize) callconv(.c) ?CFTypeRef, "CFArrayGetValueAtIndex") orelse return error.MissingQuartzSymbol,
            .dictionary_value = core_foundation.lookup(*const fn (CFTypeRef, CFTypeRef) callconv(.c) ?CFTypeRef, "CFDictionaryGetValue") orelse return error.MissingQuartzSymbol,
            .number_value = core_foundation.lookup(*const fn (CFTypeRef, isize, *anyopaque) callconv(.c) u8, "CFNumberGetValue") orelse return error.MissingQuartzSymbol,
            .string_value = core_foundation.lookup(*const fn (CFTypeRef, [*]u8, isize, u32) callconv(.c) u8, "CFStringGetCString") orelse return error.MissingQuartzSymbol,
            .release = core_foundation.lookup(*const fn (CFTypeRef) callconv(.c) void, "CFRelease") orelse return error.MissingQuartzSymbol,
            // These symbols are CFStringRef variables; lookup returns their address.
            .key_layer = (core_graphics.lookup(*const CFTypeRef, "kCGWindowLayer") orelse return error.MissingQuartzSymbol).*,
            .key_owner_name = (core_graphics.lookup(*const CFTypeRef, "kCGWindowOwnerName") orelse return error.MissingQuartzSymbol).*,
        };
    }

    pub fn deinit(self: *Quartz) void {
        self.core_graphics.close();
        self.core_foundation.close();
    }

    pub fn sample(self: *Quartz, arena: std.mem.Allocator, _: bool) !?Sample {
        const windows = self.copy_window_info(LIST_ON_SCREEN_ONLY | LIST_EXCLUDE_DESKTOP_ELEMENTS, NULL_WINDOW_ID) orelse return null;
        defer self.release(windows);
        var index: isize = 0;
        while (index < self.array_count(windows)) : (index += 1) {
            const info = self.array_value(windows, index) orelse continue;
            const layer_number = self.dictionary_value(info, self.key_layer) orelse continue;
            var layer: i32 = -1;
            if (self.number_value(layer_number, NUMBER_SINT32, &layer) == 0 or layer != 0) continue;
            const owner = self.dictionary_value(info, self.key_owner_name) orelse return null;
            var name: [NAME_CAPACITY]u8 = undefined;
            if (self.string_value(owner, &name, NAME_CAPACITY, STRING_ENCODING_UTF8) == 0) return null;
            return .{
                .process_name = try arena.dupe(u8, std.mem.sliceTo(&name, 0)),
                .process_title = null,
            };
        }
        return null;
    }
};
