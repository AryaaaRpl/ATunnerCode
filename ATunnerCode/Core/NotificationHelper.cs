using System;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Windows;
using System.Windows.Media;
using WinForms = System.Windows.Forms;

namespace T480sTuner.Core
{
    public static class NotificationHelper
    {
        private static MediaPlayer _player;
        private static string _cachedSoundPath;

        public static bool IsUserInFullscreen()
        {
            try
            {
                int state;
                if (NativeMethods.SHQueryUserNotificationState(out state) == 0)
                {
                    // 2 = QUNS_BUSY, 3 = QUNS_RUNNING_D3D_FULL_SCREEN, 4 = QUNS_PRESENTATION_MODE
                    if (state == 2 || state == 3 || state == 4)
                        return true;
                }
            }
            catch { }

            try
            {
                IntPtr hwnd = NativeMethods.GetForegroundWindow();
                if (hwnd == IntPtr.Zero || hwnd == NativeMethods.GetShellWindow() || hwnd == NativeMethods.GetDesktopWindow())
                    return false;

                uint pid;
                NativeMethods.GetWindowThreadProcessId(hwnd, out pid);
                if (pid == (uint)Process.GetCurrentProcess().Id)
                    return false;

                try
                {
                    using (Process p = Process.GetProcessById((int)pid))
                    {
                        if (string.Equals(p.ProcessName, "explorer", StringComparison.OrdinalIgnoreCase))
                            return false;
                    }
                }
                catch { }

                NativeMethods.RECT r;
                if (NativeMethods.GetWindowRect(hwnd, out r))
                {
                    var scr = WinForms.Screen.FromHandle(hwnd).Bounds;
                    int w = r.Right - r.Left;
                    int h = r.Bottom - r.Top;
                    if (w >= scr.Width && h >= scr.Height)
                        return true;
                }
            }
            catch { }

            return false;
        }

        public static void PlayNotifySound()
        {
            try
            {
                string path = EnsureSoundExtracted();
                if (string.IsNullOrEmpty(path) || !File.Exists(path))
                    return;

                Action playAction = delegate
                {
                    try
                    {
                        if (_player == null)
                            _player = new MediaPlayer();
                        _player.Stop();
                        _player.Open(new Uri(path, UriKind.Absolute));
                        _player.Volume = 0.85;
                        _player.Play();
                    }
                    catch { }
                };

                if (Application.Current != null && Application.Current.Dispatcher != null)
                    Application.Current.Dispatcher.BeginInvoke(playAction);
                else
                    playAction();
            }
            catch { }
        }

        private static string EnsureSoundExtracted()
        {
            if (!string.IsNullOrEmpty(_cachedSoundPath) && File.Exists(_cachedSoundPath))
                return _cachedSoundPath;

            try
            {
                string tempPath = Path.Combine(Path.GetTempPath(), "ATunnerCode_notify.mp3");
                Assembly asm = Assembly.GetExecutingAssembly();
                using (Stream s = asm.GetManifestResourceStream("ATunnerCode.notify.mp3"))
                {
                    if (s != null)
                    {
                        bool needWrite = !File.Exists(tempPath) || new FileInfo(tempPath).Length != s.Length;
                        if (needWrite)
                        {
                            using (FileStream fs = File.Create(tempPath))
                                s.CopyTo(fs);
                        }
                        _cachedSoundPath = tempPath;
                        return tempPath;
                    }
                }

                string localPath = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "notify.mp3");
                if (File.Exists(localPath))
                {
                    _cachedSoundPath = localPath;
                    return localPath;
                }
            }
            catch { }

            return null;
        }
    }
}
