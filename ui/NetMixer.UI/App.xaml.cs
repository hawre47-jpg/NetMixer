using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Windows;
using Forms = System.Windows.Forms;

namespace NetMixer.UI;

public partial class App : System.Windows.Application
{
    private Forms.NotifyIcon? _trayIcon;
    private MainWindow? _flyout;
    private Process? _engineProcess;

    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);
        TryStartBundledEngine();

        _flyout = new MainWindow();

        _trayIcon = new Forms.NotifyIcon
        {
            Text = "NetMixer — Per-App Bandwidth Mixer",
            Icon = LoadAppIcon() ?? CreateMixerIcon(),
            Visible = true
        };

        _trayIcon.MouseClick += (_, args) =>
        {
            if (args.Button == Forms.MouseButtons.Left)
                ToggleFlyout();
        };

        var menu = new Forms.ContextMenuStrip();
        menu.Items.Add("Open NetMixer", null, (_, _) => ToggleFlyout(forceShow: true));
        menu.Items.Add(new Forms.ToolStripSeparator());
        menu.Items.Add("Exit", null, (_, _) => ShutdownApp());
        _trayIcon.ContextMenuStrip = menu;

        // Show flyout on first launch so user immediately sees it
        ToggleFlyout(forceShow: true);
    }

    private void ToggleFlyout(bool forceShow = false)
    {
        if (_flyout is null) return;
        if (_flyout.IsVisible && !forceShow)
        {
            _flyout.Hide();
            return;
        }
        _flyout.PositionAboveTaskbar();
        _flyout.Show();
        _flyout.Activate();
    }

    private void TryStartBundledEngine()
    {
        try
        {
            foreach (var old in Process.GetProcessesByName("netmixer-engine"))
            {
                try { old.Kill(); old.WaitForExit(500); } catch { }
            }

            var baseDir = AppContext.BaseDirectory;
            var engineExe = Path.Combine(baseDir, "netmixer-engine.exe");
            if (!File.Exists(engineExe)) return;

            _engineProcess = Process.Start(new ProcessStartInfo
            {
                FileName = engineExe,
                UseShellExecute = true,
                CreateNoWindow = true,
                WindowStyle = ProcessWindowStyle.Hidden
            });
        }
        catch
        {
            // UI runs gracefully in standalone/demo mode if engine cannot start
        }
    }

    private void ShutdownApp()
    {
        if (_trayIcon is not null)
        {
            _trayIcon.Visible = false;
            _trayIcon.Dispose();
        }
        try
        {
            if (_engineProcess is { HasExited: false })
                _engineProcess.Kill();
        }
        catch { }
        Shutdown();
    }

    private static Icon? LoadAppIcon()
    {
        try
        {
            var exe = Environment.ProcessPath;
            return !string.IsNullOrEmpty(exe) ? Icon.ExtractAssociatedIcon(exe) : null;
        }
        catch { return null; }
    }

    private static Icon CreateMixerIcon()
    {
        using var bmp = new Bitmap(32, 32);
        using var g = Graphics.FromImage(bmp);
        g.Clear(Color.Transparent);
        using var bgBrush = new SolidBrush(Color.FromArgb(30, 144, 255));
        g.FillEllipse(bgBrush, 2, 2, 28, 28);
        using var barPen = new Pen(Color.White, 3f);
        g.DrawLine(barPen, 10, 22, 10, 12);
        g.DrawLine(barPen, 16, 22, 16, 8);
        g.DrawLine(barPen, 22, 22, 22, 15);
        return Icon.FromHandle(bmp.GetHicon());
    }
}
