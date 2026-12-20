const std = @import("std");

/// Run configuration loaded from `mint.yaml`.
pub const Config = struct {
    /// Service, unit, or agent identifier.
    name: []const u8,
    /// Absolute path of the program to keep running.
    command: []const u8,
    args: []const []const u8,
    /// Delay before restarting the program after it exits with a failure.
    restart_delay_ms: u32,
};

pub const Context = struct {
    io: std.Io,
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

/// Parses the YAML subset used by `mint.yaml`: top-level `key: value`
/// scalars, one indented `- item` list under `args`, and `#` comments.
/// A relative `command` resolves against `base_dir`.
pub fn parse(arena: std.mem.Allocator, text: []const u8, base_dir: []const u8) !Config {
    var name: ?[]const u8 = null;
    var command: ?[]const u8 = null;
    var restart_delay_ms: ?u32 = null;
    var args: std.ArrayList([]const u8) = .empty;
    var in_args = false;

    var lines = std.mem.splitScalar(u8, text, '\n');
    while (lines.next()) |raw| {
        const line = std.mem.trim(u8, stripComment(raw), " \t\r");
        if (line.len == 0) continue;

        if (raw[0] == ' ' or raw[0] == '\t') {
            if (!in_args or !std.mem.startsWith(u8, line, "- ")) return error.InvalidConfigLine;
            try args.append(arena, try unquote(arena, std.mem.trim(u8, line[2..], " \t")));
            continue;
        }

        const colon = std.mem.indexOfScalar(u8, line, ':') orelse return error.InvalidConfigLine;
        const key = line[0..colon];
        const value = try unquote(arena, std.mem.trim(u8, line[colon + 1 ..], " \t"));
        in_args = false;

        if (std.mem.eql(u8, key, "name")) {
            name = value;
        } else if (std.mem.eql(u8, key, "command")) {
            command = value;
        } else if (std.mem.eql(u8, key, "restart_delay_ms")) {
            restart_delay_ms = try std.fmt.parseInt(u32, value, 10);
        } else if (std.mem.eql(u8, key, "args")) {
            if (value.len != 0) return error.InvalidConfigLine;
            in_args = true;
        } else {
            return error.UnknownConfigKey;
        }
    }

    const command_path = command orelse return error.MissingCommand;
    return .{
        .name = name orelse return error.MissingName,
        .command = try std.fs.path.resolve(arena, &.{ base_dir, command_path }),
        .args = args.items,
        .restart_delay_ms = restart_delay_ms orelse return error.MissingRestartDelay,
    };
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
/// verbatim, so Windows paths should use single quotes or forward slashes.
fn unquote(arena: std.mem.Allocator, value: []const u8) ![]const u8 {
    if (value.len >= 2 and value[0] == '\'' and value[value.len - 1] == '\'') {
        return std.mem.replaceOwned(u8, arena, value[1 .. value.len - 1], "''", "'");
    }
    if (value.len >= 2 and value[0] == '"' and value[value.len - 1] == '"') {
        return value[1 .. value.len - 1];
    }
    return value;
}

test "parse run config" {
    var arena_state = std.heap.ArenaAllocator.init(std.testing.allocator);
    defer arena_state.deinit();
    const config = try parse(arena_state.allocator(),
        \\# keep the client running
        \\name: waken-wa-reporter
        \\command: 'C:/Program Files/Waken''s/client.exe'
        \\args:
        \\  - --autostart
        \\restart_delay_ms: 3000 # milliseconds
        \\
    , "C:/");
    try std.testing.expectEqualStrings("waken-wa-reporter", config.name);
    try std.testing.expectEqualStrings("--autostart", config.args[0]);
    try std.testing.expectEqual(@as(u32, 3000), config.restart_delay_ms);
}
