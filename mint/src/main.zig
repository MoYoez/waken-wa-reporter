//! mint keeps one program running for the logged-in user.
//!
//!   mint install   [--config <path>]  register `mint run` with the OS service manager
//!   mint uninstall [--config <path>]  remove the registration
//!   mint status    [--config <path>]  print not-installed, running, or stopped
//!   mint run       [--config <path>]  supervise `command` (invoked by the service manager)
//!
//! The config defaults to `mint.yaml` next to the executable.

const std = @import("std");
const builtin = @import("builtin");

const config = @import("config.zig");
const platform = if (builtin.os.tag == .windows) @import("windows.zig") else @import("unix.zig");

const Action = enum { install, uninstall, status, run };

pub fn main(init: std.process.Init) !void {
    const arena = init.arena.allocator();
    const io = init.io;
    const argv = try init.minimal.args.toSlice(arena);

    const action = if (argv.len >= 2) std.meta.stringToEnum(Action, argv[1]) else null;
    if (action == null or !(argv.len == 2 or (argv.len == 4 and std.mem.eql(u8, argv[2], "--config")))) {
        return error.Usage;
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
        .arena = arena,
        .environ = init.environ_map,
        .config = try config.parse(arena, text, std.fs.path.dirname(config_path).?),
        .config_path = config_path,
        .exe_path = exe_path,
    };

    switch (action.?) {
        .install => try platform.install(ctx),
        .uninstall => try platform.uninstall(ctx),
        .run => try platform.run(ctx),
        .status => {
            var buffer: [32]u8 = undefined;
            var stdout = std.Io.File.stdout().writer(io, &buffer);
            try stdout.interface.print("{s}\n", .{(try platform.status(ctx)).label()});
            try stdout.interface.flush();
        },
    }
}

test {
    _ = config;
}
