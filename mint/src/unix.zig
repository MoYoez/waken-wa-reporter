//! Linux runs mint as a systemd user unit, macOS as a launchd LaunchAgent.
//! Both start `mint run` and restart it after a failure.

const std = @import("std");
const builtin = @import("builtin");

const config = @import("config.zig");
const Context = config.Context;

pub fn install(ctx: Context) !void {
    const path = try definitionPath(ctx);
    try std.Io.Dir.cwd().createDirPath(ctx.io, std.fs.path.dirname(path).?);
    try std.Io.Dir.cwd().writeFile(ctx.io, .{ .sub_path = path, .data = try definition(ctx) });
    switch (builtin.os.tag) {
        .linux => {
            try exec(ctx, &.{ "systemctl", "--user", "daemon-reload" });
            try exec(ctx, &.{ "systemctl", "--user", "enable", "--now", try unitName(ctx) });
        },
        .macos => try exec(ctx, &.{ "launchctl", "bootstrap", try domain(ctx), path }),
        else => @compileError("unsupported OS"),
    }
}

pub fn uninstall(ctx: Context) !void {
    const path = try definitionPath(ctx);
    switch (builtin.os.tag) {
        .linux => try exec(ctx, &.{ "systemctl", "--user", "disable", "--now", try unitName(ctx) }),
        .macos => try exec(ctx, &.{ "launchctl", "bootout", try serviceTarget(ctx) }),
        else => @compileError("unsupported OS"),
    }
    try std.Io.Dir.cwd().deleteFile(ctx.io, path);
    if (builtin.os.tag == .linux) try exec(ctx, &.{ "systemctl", "--user", "daemon-reload" });
}

pub fn status(ctx: Context) !config.State {
    std.Io.Dir.cwd().access(ctx.io, try definitionPath(ctx), .{}) catch |err| switch (err) {
        error.FileNotFound => return .not_installed,
        else => return err,
    };
    const result = switch (builtin.os.tag) {
        .linux => try std.process.run(ctx.arena, ctx.io, .{
            .argv = &.{ "systemctl", "--user", "is-active", try unitName(ctx) },
        }),
        .macos => try std.process.run(ctx.arena, ctx.io, .{
            .argv = &.{ "launchctl", "print", try serviceTarget(ctx) },
        }),
        else => @compileError("unsupported OS"),
    };
    return if (result.term.success()) .running else .stopped;
}

fn exec(ctx: Context, argv: []const []const u8) !void {
    var child = try std.process.spawn(ctx.io, .{ .argv = argv });
    if (!(try child.wait(ctx.io)).success()) return error.CommandFailed;
}

fn home(ctx: Context) ![]const u8 {
    return ctx.environ.get("HOME") orelse error.HomeNotSet;
}

fn unitName(ctx: Context) ![]const u8 {
    return std.fmt.allocPrint(ctx.arena, "{s}.service", .{ctx.config.name});
}

fn domain(ctx: Context) ![]const u8 {
    return std.fmt.allocPrint(ctx.arena, "gui/{d}", .{std.c.getuid()});
}

fn serviceTarget(ctx: Context) ![]const u8 {
    return std.fmt.allocPrint(ctx.arena, "{s}/{s}", .{ try domain(ctx), ctx.config.name });
}

fn definitionPath(ctx: Context) ![]const u8 {
    return switch (builtin.os.tag) {
        .linux => std.fs.path.join(ctx.arena, &.{
            ctx.environ.get("XDG_CONFIG_HOME") orelse try std.fs.path.join(ctx.arena, &.{ try home(ctx), ".config" }),
            "systemd",
            "user",
            try unitName(ctx),
        }),
        .macos => std.fmt.allocPrint(ctx.arena, "{s}/Library/LaunchAgents/{s}.plist", .{ try home(ctx), ctx.config.name }),
        else => @compileError("unsupported OS"),
    };
}

fn definition(ctx: Context) ![]const u8 {
    return switch (builtin.os.tag) {
        // Foreground mode follows the desktop session; static mode starts with
        // the user manager (at boot when lingering is enabled).
        .linux => std.fmt.allocPrint(ctx.arena,
            \\[Unit]
            \\Description={s}
            \\{s}
            \\
            \\[Service]
            \\ExecStart="{s}" run --config "{s}"
            \\Restart=on-failure
            \\RestartSec=10
            \\
            \\[Install]
            \\WantedBy={s}
            \\
        , .{
            ctx.config.name,
            switch (ctx.config.mode) {
                .foreground => "After=graphical-session.target\nPartOf=graphical-session.target",
                .static => "After=network-online.target",
            },
            ctx.exe_path,
            ctx.config_path,
            switch (ctx.config.mode) {
                .foreground => "graphical-session.target",
                .static => "default.target",
            },
        }),
        .macos => std.fmt.allocPrint(ctx.arena,
            \\<?xml version="1.0" encoding="UTF-8"?>
            \\<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
            \\<plist version="1.0">
            \\<dict>
            \\  <key>Label</key><string>{s}</string>
            \\  <key>ProgramArguments</key>
            \\  <array><string>{s}</string><string>run</string><string>--config</string><string>{s}</string></array>
            \\  <key>RunAtLoad</key><true/>
            \\  <key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>
            \\  <key>StandardErrorPath</key><string>{s}/Library/Logs/{s}.log</string>
            \\</dict>
            \\</plist>
            \\
        , .{ ctx.config.name, ctx.exe_path, ctx.config_path, try home(ctx), ctx.config.name }),
        else => @compileError("unsupported OS"),
    };
}
