//! mint is a minimal Waken-Wa reporter: it reads `mint.yaml` and reports the
//! foreground app, or a fixed status, to a Waken-Wa site.
//!
//!   mint run       [--config <path>]  report until stopped
//!   mint install   [--config <path>]  run mint as a service at startup
//!   mint uninstall [--config <path>]  remove the service
//!   mint status    [--config <path>]  print not-installed, running, or stopped
//!   mint key                          print a new random device_key
//!
//! The config defaults to `mint.yaml` next to the executable. On Windows the
//! service manager starts `mint service`.

const std = @import("std");
const builtin = @import("builtin");

const config = @import("config.zig");
const report = @import("report.zig");
const platform = if (builtin.os.tag == .windows) @import("windows.zig") else @import("unix.zig");

const Command = enum { run, install, uninstall, status, key, service };
const DEVICE_KEY_BYTES = 16;

pub fn main(init: std.process.Init) !void {
    const arena = init.arena.allocator();
    const io = init.io;
    const argv = try init.minimal.args.toSlice(arena);

    const command = if (argv.len >= 2) std.meta.stringToEnum(Command, argv[1]) else null;
    if (command == null or !(argv.len == 2 or (argv.len == 4 and std.mem.eql(u8, argv[2], "--config")))) {
        return error.Usage;
    }

    var buffer: [128]u8 = undefined;
    var stdout = std.Io.File.stdout().writer(io, &buffer);
    if (command.? == .key) {
        var bytes: [DEVICE_KEY_BYTES]u8 = undefined;
        try io.randomSecure(&bytes);
        try stdout.interface.print("{x}\n", .{&bytes});
        return stdout.interface.flush();
    }

    const exe_path = try std.process.executablePathAlloc(io, arena);
    const config_arg = if (argv.len == 4)
        argv[3]
    else
        try std.fs.path.join(arena, &.{ std.fs.path.dirname(exe_path).?, "mint.yaml" });
    const config_path = try std.Io.Dir.cwd().realPathFileAlloc(io, config_arg, arena);
    const text = try std.Io.Dir.cwd().readFileAlloc(io, config_path, arena, .limited(64 * 1024));

    const ctx: config.Context = .{
        .io = io,
        .gpa = init.gpa,
        .arena = arena,
        .environ = init.environ_map,
        .config = try config.parse(arena, text),
        .config_path = config_path,
        .exe_path = exe_path,
    };

    switch (command.?) {
        .run => try report.run(ctx, .sleep),
        .install => try platform.install(ctx),
        .uninstall => try platform.uninstall(ctx),
        .status => {
            try stdout.interface.print("{s}\n", .{(try platform.status(ctx)).label()});
            try stdout.interface.flush();
        },
        .service => if (builtin.os.tag == .windows) try platform.service(ctx) else return error.Usage,
        .key => unreachable,
    }
}

test {
    _ = config;
}
