//! The report loop: sample every `interval_seconds`, send when the status
//! changes or `heartbeat_seconds` have passed, using the same request as the
//! Waken-Wa Reporter client (`POST /api/activity`).

const std = @import("std");

const config = @import("config.zig");
const foreground = @import("foreground.zig");

/// How the loop waits between samples. `event` returns false when the
/// Windows service is asked to stop.
pub const Wait = union(enum) {
    sleep,
    event: *const fn (milliseconds: u32) bool,
};

/// The last status the server accepted, kept to skip unchanged reports.
const Sent = struct {
    name: std.ArrayList(u8) = .empty,
    title: std.ArrayList(u8) = .empty,
    has_title: bool = false,
    at_seconds: i64 = 0,
    valid: bool = false,

    fn matches(sent: *const Sent, sample: foreground.Sample) bool {
        if (!sent.valid or !std.mem.eql(u8, sent.name.items, sample.process_name)) return false;
        const title = sample.process_title orelse return !sent.has_title;
        return sent.has_title and std.mem.eql(u8, sent.title.items, title);
    }

    fn store(sent: *Sent, gpa: std.mem.Allocator, sample: foreground.Sample, now: i64) !void {
        sent.name.clearRetainingCapacity();
        try sent.name.appendSlice(gpa, sample.process_name);
        sent.title.clearRetainingCapacity();
        sent.has_title = sample.process_title != null;
        if (sample.process_title) |title| try sent.title.appendSlice(gpa, title);
        sent.at_seconds = now;
        sent.valid = true;
    }
};

pub fn run(ctx: config.Context, wait: Wait) !void {
    const cfg = ctx.config;
    var client: std.http.Client = .{ .allocator = ctx.gpa, .io = ctx.io };
    defer client.deinit();
    var sampler: ?foreground.Sampler = if (cfg.mode == .foreground) try foreground.Sampler.init(ctx.io) else null;
    defer if (sampler) |*s| s.deinit();

    const url = try std.fmt.allocPrint(ctx.arena, "{s}/api/activity", .{cfg.base_url});
    const authorization = try std.fmt.allocPrint(ctx.arena, "Bearer {s}", .{cfg.token});
    var sent: Sent = .{};
    defer {
        sent.name.deinit(ctx.gpa);
        sent.title.deinit(ctx.gpa);
    }
    std.log.info("reporting {t} status of {s} to {s}", .{ cfg.mode, cfg.device, cfg.base_url });

    while (true) {
        var arena_state = std.heap.ArenaAllocator.init(ctx.gpa);
        defer arena_state.deinit();
        const arena = arena_state.allocator();

        const sample: ?foreground.Sample = switch (cfg.mode) {
            .foreground => try sampler.?.sample(arena, cfg.window_title),
            .static => .{ .process_name = cfg.status_name, .process_title = cfg.status_title },
        };
        if (sample) |current| {
            const now = std.Io.Clock.awake.now(ctx.io).toSeconds();
            if (!sent.matches(current) or now - sent.at_seconds >= cfg.heartbeat_seconds) {
                if (try send(arena, &client, url, authorization, cfg, current)) try sent.store(ctx.gpa, current, now);
            }
        }

        switch (wait) {
            .sleep => try ctx.io.sleep(.fromSeconds(cfg.interval_seconds), .awake),
            .event => |wait_for_stop| if (!wait_for_stop(cfg.interval_seconds * std.time.ms_per_s)) return,
        }
    }
}

/// Returns true when the server took the report (or holds it for approval).
/// Network errors and server errors are retried on the next sample; a
/// rejected request means the config is wrong and stops mint.
fn send(
    arena: std.mem.Allocator,
    client: *std.http.Client,
    url: []const u8,
    authorization: []const u8,
    cfg: config.Config,
    sample: foreground.Sample,
) !bool {
    const body = try std.json.Stringify.valueAlloc(arena, .{
        .generatedHashKey = cfg.device_key,
        .device = cfg.device,
        .device_type = @tagName(cfg.device_type),
        .push_mode = "realtime",
        .process_name = sample.process_name,
        .process_title = sample.process_title,
    }, .{});
    var response: std.Io.Writer.Allocating = .init(arena);
    const result = client.fetch(.{
        .location = .{ .url = url },
        .method = .POST,
        .payload = body,
        // Reports are seconds apart; servers close idle connections before the next one.
        .keep_alive = false,
        .headers = .{
            .content_type = .{ .override = "application/json" },
            .authorization = .{ .override = authorization },
        },
        .response_writer = &response.writer,
    }) catch |err| {
        std.log.warn("report failed, retrying: {t}", .{err});
        return false;
    };

    const code = @backingInt(result.status);
    switch (result.status) {
        .ok, .created => return true,
        .accepted => {
            std.log.info("the device is waiting for approval in the Waken-Wa admin panel", .{});
            return true;
        },
        .bad_request, .unauthorized, .forbidden, .not_found => {
            std.log.err("the server rejected the report ({d}): {s}", .{ code, response.written() });
            return error.ReportRejected;
        },
        else => {
            std.log.warn("the server answered {d}, retrying", .{code});
            return false;
        },
    }
}
