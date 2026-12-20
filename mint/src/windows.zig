//! Windows runs mint as an SCM service under LocalSystem (`mint service`).
//! Static mode reports from the service itself. Foreground mode needs the
//! user's desktop, which session 0 cannot see, so the service starts
//! `mint run` in the active user session and restarts it if it exits.

const std = @import("std");
const windows = std.os.windows;

const config = @import("config.zig");
const report = @import("report.zig");
const Context = config.Context;

const BOOL = windows.BOOL;
const DWORD = windows.DWORD;
const HANDLE = windows.HANDLE;
const LPCWSTR = [*:0]const u16;
const LPWSTR = [*:0]u16;
const SC_HANDLE = *opaque {};
const SERVICE_STATUS_HANDLE = *opaque {};

const SERVICE_STATUS = extern struct {
    dwServiceType: DWORD = SERVICE_WIN32_OWN_PROCESS,
    dwCurrentState: DWORD,
    dwControlsAccepted: DWORD = 0,
    dwWin32ExitCode: DWORD = 0,
    dwServiceSpecificExitCode: DWORD = 0,
    dwCheckPoint: DWORD = 0,
    dwWaitHint: DWORD = 0,
};

const SERVICE_TABLE_ENTRYW = extern struct {
    lpServiceName: ?LPWSTR,
    lpServiceProc: ?*const fn (DWORD, ?[*]LPWSTR) callconv(.winapi) void,
};

const PROCESS_INFORMATION = extern struct {
    hProcess: HANDLE,
    hThread: HANDLE,
    dwProcessId: DWORD,
    dwThreadId: DWORD,
};

const SC_MANAGER_CONNECT = 0x0001;
const SC_MANAGER_CREATE_SERVICE = 0x0002;
const SERVICE_QUERY_STATUS = 0x0004;
const SERVICE_START = 0x0010;
const SERVICE_STOP = 0x0020;
const DELETE = 0x00010000;
const SERVICE_WIN32_OWN_PROCESS = 0x10;
const SERVICE_AUTO_START = 2;
const SERVICE_ERROR_NORMAL = 1;
const SERVICE_CONTROL_STOP = 1;
const SERVICE_CONTROL_SESSIONCHANGE = 0x0E;
const SERVICE_ACCEPT_STOP = 0x01;
const SERVICE_ACCEPT_SESSIONCHANGE = 0x80;
const SERVICE_STOPPED = 1;
const SERVICE_STOP_PENDING = 3;
const SERVICE_RUNNING = 4;
const WTS_SESSION_LOGON = 5;
const NO_SESSION = 0xFFFFFFFF;
const INFINITE = 0xFFFFFFFF;
const NO_USER_POLL_MS = 5000;
const RESTART_DELAY_MS = 10_000;
const CREATE_NO_WINDOW = 0x08000000;
const CREATE_UNICODE_ENVIRONMENT = 0x00000400;
const ERROR_ACCESS_DENIED = 5;
const ERROR_SERVICE_DOES_NOT_EXIST = 1060;
const ERROR_SERVICE_NOT_ACTIVE = 1062;
const ERROR_SERVICE_EXISTS = 1073;

extern "advapi32" fn OpenSCManagerW(?LPCWSTR, ?LPCWSTR, DWORD) callconv(.winapi) ?SC_HANDLE;
extern "advapi32" fn CreateServiceW(SC_HANDLE, LPCWSTR, LPCWSTR, DWORD, DWORD, DWORD, DWORD, LPCWSTR, ?LPCWSTR, ?*DWORD, ?LPCWSTR, ?LPCWSTR, ?LPCWSTR) callconv(.winapi) ?SC_HANDLE;
extern "advapi32" fn OpenServiceW(SC_HANDLE, LPCWSTR, DWORD) callconv(.winapi) ?SC_HANDLE;
extern "advapi32" fn StartServiceW(SC_HANDLE, DWORD, ?[*]LPCWSTR) callconv(.winapi) BOOL;
extern "advapi32" fn ControlService(SC_HANDLE, DWORD, *SERVICE_STATUS) callconv(.winapi) BOOL;
extern "advapi32" fn QueryServiceStatus(SC_HANDLE, *SERVICE_STATUS) callconv(.winapi) BOOL;
extern "advapi32" fn DeleteService(SC_HANDLE) callconv(.winapi) BOOL;
extern "advapi32" fn CloseServiceHandle(SC_HANDLE) callconv(.winapi) BOOL;
extern "advapi32" fn StartServiceCtrlDispatcherW([*]const SERVICE_TABLE_ENTRYW) callconv(.winapi) BOOL;
extern "advapi32" fn RegisterServiceCtrlHandlerExW(LPCWSTR, *const fn (DWORD, DWORD, ?*anyopaque, ?*anyopaque) callconv(.winapi) DWORD, ?*anyopaque) callconv(.winapi) ?SERVICE_STATUS_HANDLE;
extern "advapi32" fn SetServiceStatus(SERVICE_STATUS_HANDLE, *SERVICE_STATUS) callconv(.winapi) BOOL;
extern "advapi32" fn CreateProcessAsUserW(HANDLE, ?LPCWSTR, LPWSTR, ?*anyopaque, ?*anyopaque, BOOL, DWORD, ?*anyopaque, LPCWSTR, *windows.STARTUPINFOW, *PROCESS_INFORMATION) callconv(.winapi) BOOL;
extern "wtsapi32" fn WTSQueryUserToken(DWORD, *HANDLE) callconv(.winapi) BOOL;
extern "userenv" fn CreateEnvironmentBlock(*?*anyopaque, HANDLE, BOOL) callconv(.winapi) BOOL;
extern "userenv" fn DestroyEnvironmentBlock(*anyopaque) callconv(.winapi) BOOL;
extern "kernel32" fn WTSGetActiveConsoleSessionId() callconv(.winapi) DWORD;
extern "kernel32" fn CreateEventW(?*anyopaque, BOOL, BOOL, ?LPCWSTR) callconv(.winapi) ?HANDLE;
extern "kernel32" fn SetEvent(HANDLE) callconv(.winapi) BOOL;
extern "kernel32" fn WaitForMultipleObjects(DWORD, [*]const HANDLE, BOOL, DWORD) callconv(.winapi) DWORD;
extern "kernel32" fn TerminateProcess(HANDLE, c_uint) callconv(.winapi) BOOL;
extern "kernel32" fn CloseHandle(HANDLE) callconv(.winapi) BOOL;

pub fn install(ctx: Context) !void {
    const manager = OpenSCManagerW(null, null, SC_MANAGER_CREATE_SERVICE) orelse return lastError();
    defer _ = CloseServiceHandle(manager);
    const name = try wide(ctx, ctx.config.name);
    const command = try std.fmt.allocPrint(ctx.arena, "\"{s}\" service --config \"{s}\"", .{ ctx.exe_path, ctx.config_path });
    const handle = CreateServiceW(manager, name, name, SERVICE_START, SERVICE_WIN32_OWN_PROCESS, SERVICE_AUTO_START, SERVICE_ERROR_NORMAL, try wide(ctx, command), null, null, null, null, null) orelse return lastError();
    defer _ = CloseServiceHandle(handle);
    if (!StartServiceW(handle, 0, null).toBool()) return lastError();
}

pub fn uninstall(ctx: Context) !void {
    const manager = OpenSCManagerW(null, null, SC_MANAGER_CONNECT) orelse return lastError();
    defer _ = CloseServiceHandle(manager);
    const handle = OpenServiceW(manager, try wide(ctx, ctx.config.name), SERVICE_STOP | DELETE) orelse return lastError();
    defer _ = CloseServiceHandle(handle);
    var service_status: SERVICE_STATUS = .{ .dwCurrentState = 0 };
    if (!ControlService(handle, SERVICE_CONTROL_STOP, &service_status).toBool() and lastErrorCode() != ERROR_SERVICE_NOT_ACTIVE) return lastError();
    if (!DeleteService(handle).toBool()) return lastError();
}

pub fn status(ctx: Context) !config.State {
    const manager = OpenSCManagerW(null, null, SC_MANAGER_CONNECT) orelse return lastError();
    defer _ = CloseServiceHandle(manager);
    const handle = OpenServiceW(manager, try wide(ctx, ctx.config.name), SERVICE_QUERY_STATUS) orelse {
        if (lastErrorCode() == ERROR_SERVICE_DOES_NOT_EXIST) return .not_installed;
        return lastError();
    };
    defer _ = CloseServiceHandle(handle);
    var service_status: SERVICE_STATUS = .{ .dwCurrentState = 0 };
    if (!QueryServiceStatus(handle, &service_status).toBool()) return lastError();
    return if (service_status.dwCurrentState == SERVICE_RUNNING) .running else .stopped;
}

// Service callbacks use the C ABI, so the runtime state lives in globals.
var service_ctx: Context = undefined;
var service_name: LPWSTR = undefined;
var status_handle: SERVICE_STATUS_HANDLE = undefined;
var stop_event: HANDLE = undefined;
var logon_event: HANDLE = undefined;

/// Entry point the SCM starts (`mint service`).
pub fn service(ctx: Context) !void {
    service_ctx = ctx;
    service_name = try std.unicode.utf8ToUtf16LeAllocZ(ctx.arena, ctx.config.name);
    stop_event = CreateEventW(null, .FALSE, .FALSE, null) orelse return lastError();
    logon_event = CreateEventW(null, .FALSE, .FALSE, null) orelse return lastError();
    const table = [_]SERVICE_TABLE_ENTRYW{
        .{ .lpServiceName = service_name, .lpServiceProc = serviceMain },
        .{ .lpServiceName = null, .lpServiceProc = null },
    };
    if (!StartServiceCtrlDispatcherW(&table).toBool()) return lastError();
}

fn serviceMain(_: DWORD, _: ?[*]LPWSTR) callconv(.winapi) void {
    status_handle = RegisterServiceCtrlHandlerExW(service_name, controlHandler, null) orelse return;
    setState(SERVICE_RUNNING);
    const result = switch (service_ctx.config.mode) {
        .static => report.run(service_ctx, .{ .event = waitForStop }),
        .foreground => superviseReporter(),
    };
    result catch |err| std.log.err("service stopped: {t}", .{err});
    setState(SERVICE_STOPPED);
}

fn controlHandler(control: DWORD, event_type: DWORD, _: ?*anyopaque, _: ?*anyopaque) callconv(.winapi) DWORD {
    switch (control) {
        SERVICE_CONTROL_STOP => {
            setState(SERVICE_STOP_PENDING);
            _ = SetEvent(stop_event);
        },
        SERVICE_CONTROL_SESSIONCHANGE => if (event_type == WTS_SESSION_LOGON) {
            _ = SetEvent(logon_event);
        },
        else => {},
    }
    return 0;
}

fn setState(state: DWORD) void {
    var service_status: SERVICE_STATUS = .{
        .dwCurrentState = state,
        .dwControlsAccepted = if (state == SERVICE_RUNNING) SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SESSIONCHANGE else 0,
    };
    _ = SetServiceStatus(status_handle, &service_status);
}

/// Returns the index of the signaled handle, or null on timeout.
fn waitAny(handles: []const HANDLE, timeout_ms: DWORD) ?usize {
    const result = WaitForMultipleObjects(@intCast(handles.len), handles.ptr, .FALSE, timeout_ms);
    return if (result < handles.len) result else null;
}

fn waitForStop(milliseconds: u32) bool {
    return waitAny(&.{stop_event}, milliseconds) == null;
}

/// Keeps `mint run` alive in the active user session until the service stops.
fn superviseReporter() !void {
    while (true) {
        const process = try startInUserSession() orelse {
            // Nobody is logged on yet: wake on logon, or poll as a fallback.
            if (waitAny(&.{ stop_event, logon_event }, NO_USER_POLL_MS) == 0) return;
            continue;
        };
        defer _ = CloseHandle(process);
        if (waitAny(&.{ stop_event, process }, INFINITE) == 0) {
            _ = TerminateProcess(process, 0);
            return;
        }
        // The reporter exited (logoff, crash, or a rejected config): retry later.
        if (waitAny(&.{stop_event}, RESTART_DELAY_MS) == 0) return;
    }
}

fn startInUserSession() !?HANDLE {
    const session = WTSGetActiveConsoleSessionId();
    if (session == NO_SESSION) return null;
    var token: HANDLE = undefined;
    if (!WTSQueryUserToken(session, &token).toBool()) return null;
    defer _ = CloseHandle(token);
    var environment: ?*anyopaque = null;
    if (!CreateEnvironmentBlock(&environment, token, .FALSE).toBool()) return lastError();
    defer _ = DestroyEnvironmentBlock(environment.?);

    const ctx = service_ctx;
    const command_line = try std.fmt.allocPrint(ctx.arena, "\"{s}\" run --config \"{s}\"", .{ ctx.exe_path, ctx.config_path });
    var startup = std.mem.zeroes(windows.STARTUPINFOW);
    startup.cb = @sizeOf(windows.STARTUPINFOW);
    startup.lpDesktop = try std.unicode.utf8ToUtf16LeAllocZ(ctx.arena, "winsta0\\default");
    var info: PROCESS_INFORMATION = undefined;
    if (!CreateProcessAsUserW(
        token,
        null,
        try std.unicode.utf8ToUtf16LeAllocZ(ctx.arena, command_line),
        null,
        null,
        .FALSE,
        CREATE_UNICODE_ENVIRONMENT | CREATE_NO_WINDOW,
        environment,
        try wide(ctx, std.fs.path.dirname(ctx.exe_path).?),
        &startup,
        &info,
    ).toBool()) return lastError();
    _ = CloseHandle(info.hThread);
    return info.hProcess;
}

fn wide(ctx: Context, text: []const u8) !LPCWSTR {
    return try std.unicode.utf8ToUtf16LeAllocZ(ctx.arena, text);
}

fn lastErrorCode() u32 {
    return @backingInt(windows.GetLastError());
}

fn lastError() error{ AccessDenied, NotInstalled, AlreadyInstalled, Unexpected } {
    return switch (lastErrorCode()) {
        ERROR_ACCESS_DENIED => error.AccessDenied,
        ERROR_SERVICE_DOES_NOT_EXIST => error.NotInstalled,
        ERROR_SERVICE_EXISTS => error.AlreadyInstalled,
        else => |code| {
            std.log.err("win32 error {d}", .{code});
            return error.Unexpected;
        },
    };
}
