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

    [JsonPropertyName("auto_max")]
    public bool AutoMax { get; set; }

    [JsonPropertyName("driver_active")]
    public bool DriverActive { get; set; }

    [JsonPropertyName("is_elevated")]
    public bool IsElevated { get; set; }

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

public static class SystemAppFilter
{
    private static readonly HashSet<string> SystemNames = new(StringComparer.OrdinalIgnoreCase)
    {
        "system", "idle", "svchost.exe", "lsass.exe", "services.exe", "wininit.exe",
        "csrss.exe", "smss.exe", "dashost.exe", "spoolsv.exe", "searchhost.exe",
        "runtimebroker.exe", "backgroundtaskhost.exe", "taskhostw.exe", "sihost.exe",
        "dllhost.exe", "conhost.exe", "smartscreen.exe", "msmpeng.exe", "audiodg.exe",
        "fontdrvhost.exe", "aggregatorhost.exe", "widgetservice.exe", "widgets.exe",
        "explorer.exe", "lockapp.exe", "systemsettings.exe", "msedgewebview2.exe",
        "nvcontainer.exe", "nvdisplay.container.exe", "nvidia web helper.exe",
        "nvidia share.exe", "nvidia overlay.exe", "nvtelemetrycontainer.exe",
        "nahimic3.exe", "nahimicservice.exe", "rtkbtmanserv.exe", "jhi_service.exe",
        "securityhealthservice.exe", "searchindexer.exe", "wuauclt.exe",
        "postgres.exe", "pg_ctl.exe", "mysqld.exe", "mongod.exe", "redis-server.exe",
        "python.exe", "pythonw.exe", "node.exe", "language_server.exe", "codex.exe",
        "magnitude-service.exe", "magnitude-inference.exe", "netmixer-engine.exe",
        "gamingservices.exe", "gamingservicesnet.exe", "vctip.exe"
    };

    private static readonly string[] BackgroundSuffixes =
    [
        "service.exe", "-service.exe", "_service.exe",
        "helper.exe", "overlay.exe", "daemon.exe",
        "updater.exe", "server.exe", "inference.exe"
    ];

    public static bool IsSystemOrBackground(string processName, string? exePath)
    {
        if (string.IsNullOrWhiteSpace(processName)) return true;
        if (SystemNames.Contains(processName)) return true;

        foreach (var suffix in BackgroundSuffixes)
        {
            if (processName.EndsWith(suffix, StringComparison.OrdinalIgnoreCase))
                return true;
        }

        if (!string.IsNullOrWhiteSpace(exePath))
        {
            var normalized = exePath.Replace('/', '\\');
            if (normalized.Contains(@"\Windows\", StringComparison.OrdinalIgnoreCase) ||
                normalized.Contains(@"\EdgeWebView\", StringComparison.OrdinalIgnoreCase) ||
                normalized.Contains(@"\NVIDIA Corporation\", StringComparison.OrdinalIgnoreCase) ||
                normalized.Contains(@"A-Volute.Nahimic", StringComparison.OrdinalIgnoreCase))
            {
                return true;
            }
        }
        return false;
    }
}
