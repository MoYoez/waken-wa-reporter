const std = @import("std");

pub fn build(b: *std.Build) void {
    const target = b.standardTargetOptions(.{});
    const optimize = b.standardOptimizeOption(.{});

    const module = b.createModule(.{
        .root_source_file = b.path("src/main.zig"),
        .target = target,
        .optimize = optimize,
        // libX11 and the macOS frameworks are loaded with dlopen at runtime.
        .link_libc = switch (target.result.os.tag) {
            .linux, .macos => true,
            else => null,
        },
    });
    if (target.result.os.tag == .windows) {
        module.linkSystemLibrary("advapi32", .{});
        module.linkSystemLibrary("user32", .{});
        module.linkSystemLibrary("wtsapi32", .{});
        module.linkSystemLibrary("userenv", .{});
    }

    b.installArtifact(b.addExecutable(.{ .name = "mint", .root_module = module }));

    const tests = b.addTest(.{ .root_module = module });
    b.step("test", "Run unit tests").dependOn(&b.addRunArtifact(tests).step);
}
