using System.IO;
using System.IO.Pipes;
using System.Text;
using System.Text.Json;

namespace NetMixer.UI;

public sealed class IpcClient
{
    private const string PipeName = "netmixer-ipc";
    private long _nextId;

    public async Task<StatsPayloadDto?> GetStatsAsync(CancellationToken ct = default)
    {
        var json = await SendAsync("get_stats", null, ct);
        if (json is null) return null;
        using var doc = JsonDocument.Parse(json);
        if (!doc.RootElement.TryGetProperty("ok", out var okEl) || !okEl.GetBoolean())
            return null;
        if (!doc.RootElement.TryGetProperty("result", out var resEl))
            return null;
        return resEl.Deserialize<StatsPayloadDto>();
    }

    public Task<bool> SetLimitAsync(string process, int percent, bool paused, CancellationToken ct = default)
        => SendOkAsync("set_limit", new
        {
            process,
            percent = SpeedFormatter.ClampPercent(percent),
            paused
        }, ct);

    public Task<bool> SetMaxBandwidthAsync(int mbps, CancellationToken ct = default)
        => SendOkAsync("set_max_bandwidth", new { mbps = Math.Max(0, mbps) }, ct);

    public Task<bool> CleanupAsync(CancellationToken ct = default)
        => SendOkAsync("cleanup", null, ct);

    private async Task<bool> SendOkAsync(string method, object? @params, CancellationToken ct)
    {
        var json = await SendAsync(method, @params, ct);
        if (json is null) return false;
        using var doc = JsonDocument.Parse(json);
        return doc.RootElement.TryGetProperty("ok", out var okEl) && okEl.GetBoolean();
    }

    private async Task<string?> SendAsync(string method, object? @params, CancellationToken ct)
    {
        try
        {
            using var pipe = new NamedPipeClientStream(".", PipeName, PipeDirection.InOut, PipeOptions.Asynchronous);
            await pipe.ConnectAsync(350, ct);

            var req = new
            {
                id = Interlocked.Increment(ref _nextId),
                method,
                @params = @params ?? new { }
            };
            var payload = JsonSerializer.Serialize(req) + "\n";
            var bytes = Encoding.UTF8.GetBytes(payload);
            await pipe.WriteAsync(bytes, ct);
            await pipe.FlushAsync(ct);

            using var reader = new StreamReader(pipe, Encoding.UTF8, leaveOpen: true);
            return await reader.ReadLineAsync(ct);
        }
        catch
        {
            return null;
        }
    }
}
