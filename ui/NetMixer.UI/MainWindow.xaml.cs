using System.Collections.ObjectModel;
using System.ComponentModel;
using System.Drawing;
using System.IO;
using System.Runtime.CompilerServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;

namespace NetMixer.UI;

public sealed class AppRowViewModel : INotifyPropertyChanged
{
    private int _percent = 100;
    private bool _paused;
    private bool _showSlider;
    private string _speedSummary = "Active · Connected";

    public string Process { get; init; } = string.Empty;
    public string DisplayName { get; init; } = string.Empty;
    public ImageSource? Icon { get; init; }
    public bool SuppressEvents { get; set; }

    public bool ShowSlider
    {
        get => _showSlider;
        set
        {
            if (_showSlider == value) return;
            _showSlider = value;
            OnPropertyChanged();
            OnPropertyChanged(nameof(SliderVisibility));
        }
    }

    public Visibility SliderVisibility => ShowSlider ? Visibility.Visible : Visibility.Collapsed;

    public int Percent
    {
        get => _percent;
        set
        {
            var clamped = SpeedFormatter.ClampPercent(value);
            if (_percent == clamped) return;
            _percent = clamped;
            OnPropertyChanged();
            OnPropertyChanged(nameof(PercentLabel));
        }
    }

    public bool Paused
    {
        get => _paused;
        set
        {
            if (_paused == value) return;
            _paused = value;
            OnPropertyChanged();
            OnPropertyChanged(nameof(PauseLabel));
            OnPropertyChanged(nameof(PauseBg));
            OnPropertyChanged(nameof(IsSliderEnabled));
            OnPropertyChanged(nameof(PercentLabel));
        }
    }

    public string SpeedSummary
    {
        get => _speedSummary;
        set
        {
            if (_speedSummary == value) return;
            _speedSummary = value;
            OnPropertyChanged();
        }
    }

    public string PauseLabel => Paused ? "▶ Resume" : "⏸ Pause";
    public System.Windows.Media.Brush PauseBg => Paused
        ? new SolidColorBrush(System.Windows.Media.Color.FromRgb(220, 38, 38))
        : new SolidColorBrush(System.Windows.Media.Color.FromRgb(55, 65, 81));
    public bool IsSliderEnabled => !Paused;
    public string PercentLabel => Paused ? "2 KB/s" : $"{Percent}%";

    public event PropertyChangedEventHandler? PropertyChanged;
    private void OnPropertyChanged([CallerMemberName] string? name = null)
        => PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));
}

public partial class MainWindow : Window
{
    private readonly IpcClient _ipc = new();
    private readonly ObservableCollection<AppRowViewModel> _rows = new();
    private readonly Dictionary<string, ImageSource?> _iconCache = new(StringComparer.OrdinalIgnoreCase);
    private readonly DispatcherTimer _pollTimer;
    private List<AppRuleDto> _lastApps = new();
    private bool _showSystemApps;

    public MainWindow()
    {
        InitializeComponent();
        AppsList.ItemsSource = _rows;

        _pollTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(700) };
        _pollTimer.Tick += async (_, _) => await RefreshAsync();
        _pollTimer.Start();

        _ = RefreshAsync();
    }

    public void PositionAboveTaskbar()
    {
        var workArea = SystemParameters.WorkArea;
        Left = workArea.Right - Width - 12;
        Top = workArea.Bottom - Height - 12;
    }

    private async Task RefreshAsync()
    {
        var stats = await _ipc.GetStatsAsync();
        if (stats is null)
        {
            StatusText.Text = "Engine offline · Demo preview";
            DriverWarningBanner.Visibility = Visibility.Visible;
            DriverWarningText.Text = "Engine offline. Start netmixer-engine.exe as Admin with WinDivert.";
            EnsureDemoRowsIfEmpty();
            return;
        }

        if (stats.AutoMax && AutoMaxItem is not null)
        {
            var mbps = Math.Max(1, (int)Math.Round(stats.MaxBps / 125_000.0));
            AutoMaxItem.Content = $"Auto ({mbps}M)";
        }

        if (stats.DriverActive)
        {
            StatusText.Text = "WinDivert Active · Shaping live traffic";
            DriverWarningBanner.Visibility = Visibility.Collapsed;
        }
        else if (stats.IsElevated)
        {
            StatusText.Text = "Active · Instant App Internet Control";
            DriverWarningBanner.Visibility = Visibility.Collapsed;
        }
        else
        {
            StatusText.Text = "Monitor Mode (Needs Admin to Pause)";
            DriverWarningBanner.Visibility = Visibility.Visible;
            DriverWarningText.Text = "Click 'Run as Admin' to enable instant app Pause.";
        }

        SyncRows(stats.Apps, stats.DriverActive);
    }

    private bool _lastDriverActive;

    private void SyncRows(List<AppRuleDto> apps, bool driverActive)
    {
        _lastApps = apps;
        _lastDriverActive = driverActive;
        var filtered = apps.Where(dto =>
            _showSystemApps ||
            dto.Paused ||
            dto.Percent < 100 ||
            !SystemAppFilter.IsSystemOrBackground(dto.Process, dto.ExePath)).ToList();

        var visibleSet = new HashSet<string>(filtered.Select(a => a.Process), StringComparer.OrdinalIgnoreCase);
        for (int i = _rows.Count - 1; i >= 0; i--)
        {
            if (!visibleSet.Contains(_rows[i].Process))
                _rows.RemoveAt(i);
        }

        foreach (var dto in filtered)
        {
            var existing = _rows.FirstOrDefault(r => r.Process.Equals(dto.Process, StringComparison.OrdinalIgnoreCase));
            var summary = driverActive
                ? $"{SpeedFormatter.FormatBps(dto.DlBps)} ↓ · {SpeedFormatter.FormatBps(dto.UlBps)} ↑"
                : (dto.Paused ? "Paused · Internet blocked" : "Active · Connected");
            if (existing is not null)
            {
                existing.SuppressEvents = true;
                existing.ShowSlider = driverActive;
                existing.Percent = dto.Percent;
                existing.Paused = dto.Paused;
                existing.SpeedSummary = summary;
                existing.SuppressEvents = false;
            }
            else
            {
                _rows.Add(new AppRowViewModel
                {
                    Process = dto.Process,
                    DisplayName = Path.GetFileNameWithoutExtension(dto.Process),
                    Icon = ExtractIcon(dto.ExePath) ?? CreateFallbackIcon(dto.Process),
                    ShowSlider = driverActive,
                    Percent = dto.Percent,
                    Paused = dto.Paused,
                    SpeedSummary = summary
                });
            }
        }
    }

    private void EnsureDemoRowsIfEmpty()
    {
        if (_rows.Count > 0) return;
        _rows.Add(new AppRowViewModel { Process = "chrome.exe", DisplayName = "Google Chrome", Icon = CreateFallbackIcon("chrome.exe"), Percent = 100, SpeedSummary = "8.40 MB/s ↓ · 0.12 MB/s ↑" });
        _rows.Add(new AppRowViewModel { Process = "steam.exe", DisplayName = "Steam", Icon = CreateFallbackIcon("steam.exe"), Percent = 10, SpeedSummary = "1.20 MB/s ↓ · 42.0 KB/s ↑" });
        _rows.Add(new AppRowViewModel { Process = "discord.exe", DisplayName = "Discord", Icon = CreateFallbackIcon("discord.exe"), Percent = 100, SpeedSummary = "180.0 KB/s ↓ · 95.0 KB/s ↑" });
    }

    private ImageSource CreateFallbackIcon(string processName)
    {
        if (_iconCache.TryGetValue(processName, out var cached) && cached is not null)
            return cached;

        var hash = Math.Abs(processName.ToLowerInvariant().GetHashCode());
        var palette = new[]
        {
            System.Drawing.Color.FromArgb(66, 133, 244),
            System.Drawing.Color.FromArgb(88, 101, 242),
            System.Drawing.Color.FromArgb(16, 185, 129),
            System.Drawing.Color.FromArgb(245, 158, 11),
            System.Drawing.Color.FromArgb(236, 72, 153)
        };
        var bgColor = palette[hash % palette.Length];
        var letter = string.IsNullOrWhiteSpace(processName) ? "?" : char.ToUpperInvariant(processName[0]).ToString();

        using var bmp = new Bitmap(32, 32);
        using var g = Graphics.FromImage(bmp);
        g.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
        g.TextRenderingHint = System.Drawing.Text.TextRenderingHint.AntiAliasGridFit;
        using var bgBrush = new SolidBrush(bgColor);
        g.FillEllipse(bgBrush, 1, 1, 30, 30);
        using var font = new Font("Segoe UI", 14, System.Drawing.FontStyle.Bold, GraphicsUnit.Pixel);
        using var fgBrush = new SolidBrush(System.Drawing.Color.White);
        var sf = new StringFormat { Alignment = StringAlignment.Center, LineAlignment = StringAlignment.Center };
        g.DrawString(letter, font, fgBrush, new RectangleF(0, 0, 32, 32), sf);

        var src = Imaging.CreateBitmapSourceFromHIcon(
            bmp.GetHicon(),
            Int32Rect.Empty,
            BitmapSizeOptions.FromEmptyOptions());
        src.Freeze();
        _iconCache[processName] = src;
        return src;
    }

    private ImageSource? ExtractIcon(string exePath)
    {
        if (string.IsNullOrWhiteSpace(exePath) || !File.Exists(exePath)) return null;
        if (_iconCache.TryGetValue(exePath, out var cached)) return cached;
        try
        {
            using var icon = System.Drawing.Icon.ExtractAssociatedIcon(exePath);
            if (icon is null) return null;
            var src = Imaging.CreateBitmapSourceFromHIcon(
                icon.Handle,
                Int32Rect.Empty,
                BitmapSizeOptions.FromEmptyOptions());
            src.Freeze();
            _iconCache[exePath] = src;
            return src;
        }
        catch
        {
            return null;
        }
    }

    private async void AppSlider_ValueChanged(object sender, RoutedPropertyChangedEventArgs<double> e)
    {
        if (sender is Slider { Tag: AppRowViewModel row } && !row.SuppressEvents)
        {
            await _ipc.SetLimitAsync(row.Process, row.Percent, row.Paused);
        }
    }

    private async void PauseButton_Click(object sender, RoutedEventArgs e)
    {
        if (sender is System.Windows.Controls.Button { Tag: AppRowViewModel row })
        {
            row.Paused = !row.Paused;
            await _ipc.SetLimitAsync(row.Process, row.Percent, row.Paused);
        }
    }

    private async void MaxSpeedCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (MaxSpeedCombo.SelectedItem is ComboBoxItem { Tag: string tag } && int.TryParse(tag, out var mbps))
        {
            await _ipc.SetMaxBandwidthAsync(mbps);
        }
    }

    private void ShowSystemToggle_Changed(object sender, RoutedEventArgs e)
    {
        _showSystemApps = ShowSystemToggle.IsChecked == true;
        ShowSystemToggle.Content = _showSystemApps ? "System: On" : "System: Off";
        SyncRows(_lastApps, _lastDriverActive);
    }

    private void RunAsAdmin_Click(object sender, RoutedEventArgs e)
    {
        try
        {
            foreach (var old in System.Diagnostics.Process.GetProcessesByName("netmixer-engine"))
            {
                try { old.Kill(); } catch { }
            }
            var exe = Path.Combine(AppContext.BaseDirectory, "NetMixer.exe");
            System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo
            {
                FileName = exe,
                UseShellExecute = true,
                Verb = "runas"
            });
            System.Windows.Application.Current.Shutdown();
        }
        catch { }
    }

    private void Window_Deactivated(object sender, EventArgs e) => Hide();
}
