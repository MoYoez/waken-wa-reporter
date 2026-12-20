const std = @import("std");

pub const Mode = enum {
    /// Report the foreground app (and window title) of the desktop session.
    foreground,
    /// Report a fixed status, for machines without a desktop.
    static,
};

pub const DeviceType = enum { desktop, tablet, mobile };

/// Run configuration loaded from `mint.yaml`.
pub const Config = struct {
    /// Service, unit, or agent name.
    name: []const u8,
    /// Waken-Wa site, without a trailing slash.
    base_url: []const u8,
    /// API token from the Waken-Wa admin panel.
    token: []const u8,
    /// Device name shown on the site.
    device: []const u8,
    /// Stable device identifier (`generatedHashKey`); `mint key` prints a new one.
    device_key: []const u8,
    device_type: DeviceType,
    mode: Mode,
    /// Seconds between samples.
    interval_seconds: u32,
    /// An unchanged status is sent again after this many seconds.
    heartbeat_seconds: u32,
    /// Foreground mode: also report the window title.
    window_title: bool,
    /// Static mode: the app name and detail line shown on the site.
    status_name: []const u8,
    status_title: ?[]const u8,
};

pub const Context = struct {
    io: std.Io,
    gpa: std.mem.Allocator,
    arena: std.mem.Allocator,
    environ: *std.process.Environ.Map,
    config: Config,
    /// Absolute path of the loaded `mint.yaml`.
    config_path: []const u8,
    /// Absolute path of the running mint executable.
    exe_path: []const u8,
};

pub const State = enum {
    not_installed,
    running,
    stopped,

    pub fn label(state: State) []const u8 {
        return switch (state) {
            .not_installed => "not-installed",
            .running => "running",
            .stopped => "stopped",
        };
    }
};

const Key = enum {
    name,
    base_url,
    token,
    device,
    device_key,
    device_type,
    mode,
    interval_seconds,
    heartbeat_seconds,
    window_title,
    status_name,
    status_title,
};

/// Parses the YAML subset used by `mint.yaml`: top-level `key: value`
/// scalars and `#` comments. Every key is required except `window_title`
/// (foreground mode only), `status_name` (static mode only) and `status_title`.
pub fn parse(arena: std.mem.Allocator, text: []const u8) !Config {
    var values: std.EnumMap(Key, []const u8) = .{};

    var lines = std.mem.splitScalar(u8, text, '\n');
    while (lines.next()) |raw| {
        const line = std.mem.trim(u8, stripComment(raw), " \t\r");
        if (line.len == 0) continue;
        if (raw[0] == ' ' or raw[0] == '\t') return error.NestedValuesNotSupported;

        const colon = std.mem.indexOfScalar(u8, line, ':') orelse return error.InvalidConfigLine;
        const key = std.meta.stringToEnum(Key, line[0..colon]) orelse return error.UnknownConfigKey;
        if (values.contains(key)) return error.DuplicateConfigKey;
        values.put(key, try unquote(arena, std.mem.trim(u8, line[colon + 1 ..], " \t")));
    }

    const base_url = std.mem.trimEnd(u8, values.get(.base_url) orelse return error.MissingBaseUrl, "/");
    if (!std.mem.startsWith(u8, base_url, "https://") and !std.mem.startsWith(u8, base_url, "http://")) {
        return error.BaseUrlNeedsHttpOrHttps;
    }
    const mode = std.meta.stringToEnum(Mode, values.get(.mode) orelse return error.MissingMode) orelse
        return error.InvalidMode;
    const interval_seconds = try std.fmt.parseInt(u32, values.get(.interval_seconds) orelse return error.MissingIntervalSeconds, 10);
    const heartbeat_seconds = try std.fmt.parseInt(u32, values.get(.heartbeat_seconds) orelse return error.MissingHeartbeatSeconds, 10);
    if (interval_seconds == 0) return error.IntervalMustBePositive;
    if (heartbeat_seconds < interval_seconds) return error.HeartbeatShorterThanInterval;

    return .{
        .name = try required(values, .name, error.MissingName),
        .base_url = base_url,
        .token = try required(values, .token, error.MissingToken),
        .device = try required(values, .device, error.MissingDevice),
        .device_key = try required(values, .device_key, error.MissingDeviceKey),
        .device_type = std.meta.stringToEnum(DeviceType, try required(values, .device_type, error.MissingDeviceType)) orelse
            return error.InvalidDeviceType,
        .mode = mode,
        .interval_seconds = interval_seconds,
        .heartbeat_seconds = heartbeat_seconds,
        .window_title = switch (mode) {
            .foreground => try parseBool(try required(values, .window_title, error.MissingWindowTitle)),
            .static => false,
        },
        .status_name = switch (mode) {
            .foreground => "",
            .static => try required(values, .status_name, error.MissingStatusName),
        },
        .status_title = values.get(.status_title),
    };
}

fn required(values: std.EnumMap(Key, []const u8), key: Key, missing: anyerror) ![]const u8 {
    const value = values.get(key) orelse return missing;
    return if (value.len == 0) missing else value;
}

fn parseBool(value: []const u8) !bool {
    if (std.mem.eql(u8, value, "true")) return true;
    if (std.mem.eql(u8, value, "false")) return false;
    return error.ExpectedTrueOrFalse;
}

/// Drops a `#` comment that starts the line or follows whitespace outside quotes.
fn stripComment(line: []const u8) []const u8 {
    var quote: u8 = 0;
    for (line, 0..) |c, i| {
        if (quote != 0) {
            if (c == quote) quote = 0;
        } else if (c == '\'' or c == '"') {
            quote = c;
        } else if (c == '#' and (i == 0 or line[i - 1] == ' ' or line[i - 1] == '\t')) {
            return line[0..i];
        }
    }
    return line;
}

/// Single quotes follow YAML (`''` is a literal quote); double quotes are taken
/// verbatim, without escape sequences.
fn unquote(arena: std.mem.Allocator, value: []const u8) ![]const u8 {
    if (value.len >= 2 and value[0] == '\'' and value[value.len - 1] == '\'') {
        return std.mem.replaceOwned(u8, arena, value[1 .. value.len - 1], "''", "'");
    }
    if (value.len >= 2 and value[0] == '"' and value[value.len - 1] == '"') {
        return value[1 .. value.len - 1];
    }
    return value;
}

test "parse foreground config" {
    var arena_state = std.heap.ArenaAllocator.init(std.testing.allocator);
    defer arena_state.deinit();
    const config = try parse(arena_state.allocator(),
        \\# report this desktop
        \\name: waken-wa-mint
        \\base_url: https://waken.example.com/
        \\token: 'abc''def'
        \\device: My PC # shown on the site
        \\device_key: 0123456789abcdef0123456789abcdef
        \\device_type: desktop
        \\mode: foreground
        \\interval_seconds: 10
        \\heartbeat_seconds: 60
        \\window_title: true
        \\status_name: unused in foreground mode
        \\
    );
    try std.testing.expectEqualStrings("https://waken.example.com", config.base_url);
    try std.testing.expectEqualStrings("abc'def", config.token);
    try std.testing.expectEqualStrings("My PC", config.device);
    try std.testing.expectEqual(Mode.foreground, config.mode);
    try std.testing.expect(config.window_title);
}

test "static mode needs a status name" {
    var arena_state = std.heap.ArenaAllocator.init(std.testing.allocator);
    defer arena_state.deinit();
    try std.testing.expectError(error.MissingStatusName, parse(arena_state.allocator(),
        \\name: mint
        \\base_url: http://127.0.0.1:3000
        \\token: t
        \\device: server
        \\device_key: k
        \\device_type: desktop
        \\mode: static
        \\interval_seconds: 30
        \\heartbeat_seconds: 60
        \\
    ));
}
