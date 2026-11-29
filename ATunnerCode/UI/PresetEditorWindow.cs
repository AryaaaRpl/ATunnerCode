using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Interop;
using T480sTuner.Core;

namespace T480sTuner.UI
{
    public class PresetEditorWindow : Window
    {
        public PresetOverride ResultOverride { get; private set; }
        public bool ResetRequested { get; private set; }

        private readonly TextBox _txtPl1;
        private readonly TextBox _txtPl2;
        private readonly TextBox _txtSstMin;
        private readonly TextBox _txtSstMax;
        private readonly TextBox _txtTsEpp;
        private readonly TextBox _txtWinEpp;

        public PresetEditorWindow(
            string profileTitle,
            int curPl1, int curPl2, int curSstMin, int curSstMax, int curTsEpp, int curWinEpp)
        {
            Title = "Edit Preset — " + profileTitle;
            Width = 480;
            SizeToContent = SizeToContent.Height;
            WindowStartupLocation = WindowStartupLocation.CenterOwner;
            ResizeMode = ResizeMode.NoResize;
            Background = ModernTheme.BgCanvas;
            Foreground = ModernTheme.TextPrimary;
            FontFamily = new System.Windows.Media.FontFamily("Segoe UI");

            Resources.MergedDictionaries.Add(ModernTheme.CreateResources());

            var root = new StackPanel { Margin = new Thickness(22) };
            root.Children.Add(new TextBlock
            {
                Text = "Sesuaikan Preset: " + profileTitle,
                FontSize = 16,
                FontWeight = FontWeights.Bold,
                Foreground = ModernTheme.TextPrimary
            });
            root.Children.Add(new TextBlock
            {
                Text = "Ubah TDP & EPP sesuai sweet spot laptop Anda. Nilai akan langsung dipakai saat preset dipilih dari Dashboard atau Tray.",
                FontSize = 12,
                Foreground = ModernTheme.TextSecondary,
                TextWrapping = TextWrapping.Wrap,
                Margin = new Thickness(0, 4, 0, 16)
            });

            var grid = new UniformGrid { Columns = 2, Margin = new Thickness(0, 0, 0, 16) };
            _txtPl1 = AddField(grid, "PL1 Sustained (Watt)", curPl1.ToString(), new Thickness(0, 0, 8, 10));
            _txtPl2 = AddField(grid, "PL2 Short Boost (Watt)", curPl2.ToString(), new Thickness(8, 0, 0, 10));
            _txtSstMin = AddField(grid, "SpeedShift Min (1–60x)", curSstMin.ToString(), new Thickness(0, 0, 8, 10));
            _txtSstMax = AddField(grid, "SpeedShift Max (1–60x)", curSstMax.ToString(), new Thickness(8, 0, 0, 10));
            _txtTsEpp = AddField(grid, "ThrottleStop EPP (0–255)", curTsEpp.ToString(), new Thickness(0, 0, 8, 0));
            _txtWinEpp = AddField(grid, "Windows EPP (0–100%)", curWinEpp.ToString(), new Thickness(8, 0, 0, 0));
            root.Children.Add(grid);

            var btnRow = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right, Margin = new Thickness(0, 8, 0, 0) };

            var btnReset = new Button
            {
                Content = "Reset Default",
                Style = (Style)Resources["ModernButton"],
                Background = ModernTheme.BgCardElevated,
                BorderBrush = ModernTheme.BorderHover,
                Margin = new Thickness(0, 0, 8, 0)
            };
            btnReset.Click += delegate
            {
                ResetRequested = true;
                DialogResult = true;
                Close();
            };

            var btnCancel = new Button
            {
                Content = "Batal",
                Style = (Style)Resources["ModernButton"],
                Background = ModernTheme.BgCard,
                BorderBrush = ModernTheme.BorderSubtle,
                Margin = new Thickness(0, 0, 8, 0)
            };
            btnCancel.Click += delegate { DialogResult = false; Close(); };

            var btnSave = new Button
            {
                Content = "Simpan Preset",
                Style = (Style)Resources["ModernButton"],
                Background = ModernTheme.AccentBlue,
                BorderBrush = ModernTheme.AccentBlue
            };
            btnSave.Click += delegate
            {
                int pl1 = Clamp(ParseInt(_txtPl1.Text, curPl1), 10, 120);
                int pl2 = Clamp(ParseInt(_txtPl2.Text, curPl2), pl1, 160);
                int sMin = Clamp(ParseInt(_txtSstMin.Text, curSstMin), 1, 60);
                int sMax = Clamp(ParseInt(_txtSstMax.Text, curSstMax), sMin, 60);
                int tsEpp = Clamp(ParseInt(_txtTsEpp.Text, curTsEpp), 0, 255);
                int winEpp = Clamp(ParseInt(_txtWinEpp.Text, curWinEpp), 0, 100);

                ResultOverride = new PresetOverride
                {
                    Pl1Watts = pl1,
                    Pl2Watts = pl2,
                    SstMin = sMin,
                    SstMax = sMax,
                    TsEpp = tsEpp,
                    WinEpp = winEpp
                };
                DialogResult = true;
                Close();
            };

            btnRow.Children.Add(btnReset);
            btnRow.Children.Add(btnCancel);
            btnRow.Children.Add(btnSave);
            root.Children.Add(btnRow);

            Content = root;
        }

        protected override void OnSourceInitialized(EventArgs e)
        {
            base.OnSourceInitialized(e);
            try
            {
                IntPtr hwnd = new WindowInteropHelper(this).Handle;
                int val = 1;
                NativeMethods.DwmSetWindowAttribute(hwnd, NativeMethods.DWMWA_USE_IMMERSIVE_DARK_MODE, ref val, sizeof(int));
            }
            catch { }
        }

        private static TextBox AddField(UniformGrid grid, string label, string val, Thickness margin)
        {
            var st = new StackPanel { Margin = margin };
            st.Children.Add(new TextBlock { Text = label, FontSize = 11.5, Foreground = ModernTheme.TextSecondary, Margin = new Thickness(0, 0, 0, 4) });
            var tb = new TextBox { Text = val };
            st.Children.Add(tb);
            grid.Children.Add(st);
            return tb;
        }

        private static int ParseInt(string s, int fallback)
        {
            int v;
            return int.TryParse(s, out v) ? v : fallback;
        }

        private static int Clamp(int val, int min, int max)
        {
            return Math.Max(min, Math.Min(max, val));
        }
    }
}
