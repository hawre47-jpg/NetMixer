using System.Text.Json.Serialization;

namespace NetMixer.UI;

public sealed class AppRuleDto
{
    [JsonPropertyName("process")]
    public string Process { get; set; } = string.Empty;

    [JsonPropertyName("exe_path")]
    public string ExePath { get; set; } = string.Empty;

    [JsonPropertyName("percent")]
    public int Percent { get; set; } = 100;

    [JsonPropertyName("paused")]
    public bool Paused { get; set; }

    [JsonPropertyName("dl_bps")]
    public ulong DlBps { get; set; }

    [JsonPropertyName("ul_bps")]
    public ulong UlBps { get; set; }
}

public sealed class StatsPayloadDto
{
    [JsonPropertyName("max_bps")]
    public ulong MaxBps { get; set; }

    [JsonPropertyName("driver_active")]
    public bool DriverActive { get; set; }

    [JsonPropertyName("apps")]
    public List<AppRuleDto> Apps { get; set; } = new();
}

public static class SpeedFormatter
{
    public static string FormatBps(ulong bytesPerSec)
    {
        if (bytesPerSec < 1024)
            return $"{bytesPerSec} B/s";
        if (bytesPerSec < 1024 * 1024)
            return $"{bytesPerSec / 1024.0:F1} KB/s";
        return $"{bytesPerSec / (1024.0 * 1024.0):F2} MB/s";
    }

    public static int ClampPercent(int percent) => Math.Clamp(percent, 0, 100);
}
