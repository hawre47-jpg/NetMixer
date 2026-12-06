using System.Text.Json;
using Xunit;

namespace NetMixer.UI.Tests;

public class UnitTests
{
    [Theory]
    [InlineData(512UL, "512 B/s")]
    [InlineData(2048UL, "2.0 KB/s")]
    [InlineData(2_621_440UL, "2.50 MB/s")]
    public void SpeedFormatter_FormatsHumanReadableUnits(ulong bps, string expected)
    {
        Assert.Equal(expected, SpeedFormatter.FormatBps(bps));
    }

    [Theory]
    [InlineData(-10, 0)]
    [InlineData(45, 45)]
    [InlineData(150, 100)]
    public void ClampPercent_BoundsBetweenZeroAndHundred(int input, int expected)
    {
        Assert.Equal(expected, SpeedFormatter.ClampPercent(input));
    }

    [Fact]
    public void StatsPayloadDto_DeserializesEngineResponse()
    {
        const string json = """
        {
          "max_bps": 12500000,
          "driver_active": true,
          "apps": [
            { "process": "chrome.exe", "exe_path": "C:\\chrome.exe", "percent": 10, "paused": false, "dl_bps": 1048576, "ul_bps": 2048 }
          ]
        }
        """;

        var dto = JsonSerializer.Deserialize<StatsPayloadDto>(json);
        Assert.NotNull(dto);
        Assert.True(dto!.DriverActive);
        Assert.Single(dto.Apps);
        Assert.Equal("chrome.exe", dto.Apps[0].Process);
        Assert.Equal(10, dto.Apps[0].Percent);
    }

    [Theory]
    [InlineData("svchost.exe", @"C:\Windows\System32\svchost.exe", true)]
    [InlineData("nvcontainer.exe", @"C:\Program Files\NVIDIA Corporation\NvContainer\nvcontainer.exe", true)]
    [InlineData("NVIDIA Overlay.exe", @"C:\Program Files\NVIDIA Corporation\NVIDIA App\CEF\NVIDIA Overlay.exe", true)]
    [InlineData("postgres.exe", "", true)]
    [InlineData("python.exe", @"C:\Users\hawre\AppData\Local\Python\pythoncore-3.14-64\python.exe", true)]
    [InlineData("Nahimic3.exe", @"C:\Program Files\WindowsApps\A-Volute.Nahimic\Nahimic3.exe", true)]
    [InlineData("msedgewebview2.exe", @"C:\Program Files (x86)\Microsoft\EdgeWebView\Application\msedgewebview2.exe", true)]
    [InlineData("language_server.exe", @"C:\Users\hawre\AppData\Local\Programs\Antigravity\resources\bin\language_server.exe", true)]
    [InlineData("chrome.exe", @"C:\Program Files\Google\Chrome\Application\chrome.exe", false)]
    [InlineData("misterdownloadmanager.exe", @"C:\Users\hawre\AppData\Local\Programs\Mister Download Manager\misterdownloadmanager.exe", false)]
    [InlineData("discord.exe", @"C:\Users\user\AppData\Local\Discord\Discord.exe", false)]
    public void SystemAppFilter_IdentifiesSystemAndBackgroundApps(string process, string path, bool expected)
    {
        Assert.Equal(expected, SystemAppFilter.IsSystemOrBackground(process, path));
    }
}
