//! Windows runs mint as an SCM service under LocalSystem. Services live in
//! session 0, so `run` starts the program inside the active user session and
//! restarts it after failures. A clean exit (the user quit) waits for the next logon.

const std = @import("std");
const windows = std.os.windows;

const config = @import("config.zig");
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

const PROCESSENTRY32W = extern struct {
    dwSize: DWORD,
    cntUsage: DWORD,
    th32ProcessID: DWORD,
    th32DefaultHeapID: usize,
    th32ModuleID: DWORD,
    cntThreads: DWORD,
    th32ParentProcessID: DWORD,
    pcPriClassBase: i32,
    dwFlags: DWORD,
    szExeFile: [260]u16,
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
const CREATE_UNICODE_ENVIRONMENT = 0x00000400;
const TH32CS_SNAPPROCESS = 0x00000002;
const SYNCHRONIZE = 0x00100000;
const PROCESS_QUERY_LIMITED_INFORMATION = 0x1000;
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
extern "kernel32" fn GetExitCodeProcess(HANDLE, *DWORD) callconv(.winapi) BOOL;
extern "kernel32" fn OpenProcess(DWORD, BOOL, DWORD) callconv(.winapi) ?HANDLE;
extern "kernel32" fn ProcessIdToSessionId(DWORD, *DWORD) callconv(.winapi) BOOL;
extern "kernel32" fn CreateToolhelp32Snapshot(DWORD, DWORD) callconv(.winapi) HANDLE;
extern "kernel32" fn Process32FirstW(HANDLE, *PROCESSENTRY32W) callconv(.winapi) BOOL;
extern "kernel32" fn Process32NextW(HANDLE, *PROCESSENTRY32W) callconv(.winapi) BOOL;
extern "kernel32" fn CloseHandle(HANDLE) callconv(.winapi) BOOL;

pub fn install(ctx: Context) !void {
    const manager = OpenSCManagerW(null, null, SC_MANAGER_CREATE_SERVICE) orelse return lastError();
    defer _ = CloseServiceHandle(manager);
    const name = try wide(ctx, ctx.config.name);
    const command = try std.fmt.allocPrint(ctx.arena, "\"{s}\" run --config \"{s}\"", .{ ctx.exe_path, ctx.config_path });
    const service = CreateServiceW(manager, name, name, SERVICE_START, SERVICE_WIN32_OWN_PROCESS, SERVICE_AUTO_START, SERVICE_ERROR_NORMAL, try wide(ctx, command), null, null, null, null, null) orelse return lastError();
    defer _ = CloseServiceHandle(service);
    if (!StartServiceW(service, 0, null).toBool()) return lastError();
}

pub fn uninstall(ctx: Context) !void {
    const manager = OpenSCManagerW(null, null, SC_MANAGER_CONNECT) orelse return lastError();
    defer _ = CloseServiceHandle(manager);
    const service = OpenServiceW(manager, try wide(ctx, ctx.config.name), SERVICE_STOP | DELETE) orelse return lastError();
    defer _ = CloseServiceHandle(service);
    var service_status: SERVICE_STATUS = .{ .dwCurrentState = 0 };
    if (!ControlService(service, SERVICE_CONTROL_STOP, &service_status).toBool() and lastErrorCode() != ERROR_SERVICE_NOT_ACTIVE) return lastError();
    if (!DeleteService(service).toBool()) return lastError();
}

pub fn status(ctx: Context) !config.State {
    const manager = OpenSCManagerW(null, null, SC_MANAGER_CONNECT) orelse return lastError();
    defer _ = CloseServiceHandle(manager);
    const service = OpenServiceW(manager, try wide(ctx, ctx.config.name), SERVICE_QUERY_STATUS) orelse {
        if (lastErrorCode() == ERROR_SERVICE_DOES_NOT_EXIST) return .not_installed;
        return lastError();
    };
    defer _ = CloseServiceHandle(service);
    var service_status: SERVICE_STATUS = .{ .dwCurrentState = 0 };
    if (!QueryServiceStatus(service, &service_status).toBool()) return lastError();
    return if (service_status.dwCurrentState == SERVICE_RUNNING) .running else .stopped;
}

// Service callbacks use the C ABI, so the runtime state lives in globals.
var service_ctx: Context = undefined;
var service_name: LPWSTR = undefined;
var status_handle: SERVICE_STATUS_HANDLE = undefined;
var stop_event: HANDLE = undefined;
var logon_event: HANDLE = undefined;

pub fn run(ctx: Context) !void {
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
    supervise() catch |err| std.log.err("supervise: {t}", .{err});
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

fn supervise() !void {
    while (true) {
        const process = try acquireProgram() orelse {
            // Nobody is logged on yet: wake on logon, or poll as a fallback.
            if (waitAny(&.{ stop_event, logon_event }, NO_USER_POLL_MS) == 0) return;
            continue;
        };
        defer _ = CloseHandle(process);
        if (waitAny(&.{ stop_event, process }, INFINITE) == 0) return;

        var exit_code: DWORD = 0;
        if (!GetExitCodeProcess(process, &exit_code).toBool()) return lastError();
        const resume_signal = if (exit_code == 0)
            waitAny(&.{ stop_event, logon_event }, INFINITE)
        else
            waitAny(&.{stop_event}, service_ctx.config.restart_delay_ms);
        if (resume_signal == 0) return;
    }
}

/// Attaches to the program already running in the active session, or starts it there.
fn acquireProgram() !?HANDLE {
    const session = WTSGetActiveConsoleSessionId();
    if (session == NO_SESSION) return null;
    if (try findRunning(session)) |process| return process;

    var token: HANDLE = undefined;
    if (!WTSQueryUserToken(session, &token).toBool()) return null;
    defer _ = CloseHandle(token);
    var environment: ?*anyopaque = null;
    if (!CreateEnvironmentBlock(&environment, token, .FALSE).toBool()) return lastError();
    defer _ = DestroyEnvironmentBlock(environment.?);

    const ctx = service_ctx;
    var command_line: std.ArrayList(u8) = .empty;
    try command_line.print(ctx.arena, "\"{s}\"", .{ctx.config.command});
    for (ctx.config.args) |arg| try command_line.print(ctx.arena, " \"{s}\"", .{arg});

    var startup = std.mem.zeroes(windows.STARTUPINFOW);
    startup.cb = @sizeOf(windows.STARTUPINFOW);
    startup.lpDesktop = try std.unicode.utf8ToUtf16LeAllocZ(ctx.arena, "winsta0\\default");
    var info: PROCESS_INFORMATION = undefined;
    if (!CreateProcessAsUserW(
        token,
        null,
        try std.unicode.utf8ToUtf16LeAllocZ(ctx.arena, command_line.items),
        null,
        null,
        .FALSE,
        CREATE_UNICODE_ENVIRONMENT,
        environment,
        try wide(ctx, std.fs.path.dirname(ctx.config.command).?),
        &startup,
        &info,
    ).toBool()) return lastError();
    _ = CloseHandle(info.hThread);
    return info.hProcess;
}

/// Finds a process in `session` whose executable name matches `command`.
fn findRunning(session: DWORD) !?HANDLE {
    const target = try std.unicode.utf8ToUtf16LeAllocZ(service_ctx.arena, std.fs.path.basename(service_ctx.config.command));
    const snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if (snapshot == windows.INVALID_HANDLE_VALUE) return lastError();
    defer _ = CloseHandle(snapshot);

    var entry: PROCESSENTRY32W = undefined;
    entry.dwSize = @sizeOf(PROCESSENTRY32W);
    var more = Process32FirstW(snapshot, &entry).toBool();
    while (more) : (more = Process32NextW(snapshot, &entry).toBool()) {
        const exe_name = std.mem.sliceTo(&entry.szExeFile, 0);
        if (!windows.eqlIgnoreCaseWtf16(exe_name, target)) continue;
        var process_session: DWORD = 0;
        if (!ProcessIdToSessionId(entry.th32ProcessID, &process_session).toBool() or process_session != session) continue;
        if (OpenProcess(SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, .FALSE, entry.th32ProcessID)) |process| return process;
    }
    return null;
}

fn wide(ctx: Context, text: []const u8) !LPCWSTR {
    return try std.unicode.utf8ToUtf16LeAllocZ(ctx.arena, text);
}

fn lastErrorCode() u32 {
    return @intFromEnum(windows.GetLastError());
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
