using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Threading;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Shapes;
using System.Windows.Threading;
using Microsoft.Win32;
using T480sTuner.Core;
using Drawing = System.Drawing;
using WinForms = System.Windows.Forms;

namespace T480sTuner.UI
{
    public class MainWindow : Window
    {
        private readonly MemoryEngine _memoryEngine = new MemoryEngine();
        private readonly PowerTuner _powerTuner = new PowerTuner();
        private readonly ThrottleStopHelper _throttleStop = new ThrottleStopHelper();
        private readonly CpuMonitor _cpuMonitor = new CpuMonitor();
        private readonly HardwareHealthEngine _healthEngine = new HardwareHealthEngine();
        private readonly AppSettings _settings;
        private readonly HardwareProfile _hardware;

        private WinForms.NotifyIcon _trayIcon;
        private DispatcherTimer _monitorTimer;
        private DateTime _lastAutoClean = DateTime.MinValue;
        private DateTime _lastPowerSync = DateTime.MinValue;
        private double _lastFreedMb = 0;
        private bool _isExiting;
        private bool _isBusy;
        private bool _isSyncingPower;
        private bool? _prevIsOnAc = null;

        // Live CPU Chart History & Before/After Comparison
        private const int MaxCpuSamples = 36;
        private readonly List<double> _cpuGhzHistory = new List<double>();
        private readonly List<double> _cpuLoadHistory = new List<double>();
        private readonly List<double> _cpuTempHistory = new List<double>();
        private double _latestCpuGhz = 0;
        private double _latestCpuLoad = 0;
        private string _currentModeName = "Memeriksa...";
        private string _beforeCompareText = "";
        private T480sProfile? _activeProfile = null;
        private readonly Dictionary<T480sProfile, double> _measuredProfileGhz = new Dictionary<T480sProfile, double>();

        // Navigation
        private readonly List<Border> _navItems = new List<Border>();
        private readonly List<UIElement> _pages = new List<UIElement>();
        private int _activePageIndex = 0;

        // Animated Progress Overlay Bar
        private Border _progressCard;
        private TextBlock _txtProgressTitle;
        private TextBlock _txtProgressPct;
        private Border _progressFill;
        private Grid _progressTrack;
        private RotateTransform _spinnerRotate;

        // Live Telemetry UI
        private TextBlock _txtSideRamPct;
        private TextBlock _txtSideRamDetail;
        private Border _sideRamFill;
        private Grid _sideRamTrack;

        private TextBlock _txtDashRamBig;
        private TextBlock _txtDashRamSub;
        private Border _dashRamFill;
        private Grid _dashRamTrack;
        private TextBlock _txtDashPowerBig;
        private TextBlock _txtDashPowerSub;
        private TextBlock _txtDashAutoBig;
        private TextBlock _txtDashAutoSub;

        // CPU Graph UI
        private TextBlock _txtCpuLiveStats;
        private TextBlock _txtCpuCompareBadge;
        private Canvas _cpuChartCanvas;
        private Polyline _cpuGhzLine;
        private Polygon _cpuGhzArea;
        private Polyline _cpuLoadLine;
        private Polyline _cpuTempLine;

        // Mode Cards UI
        private readonly Dictionary<T480sProfile, Border> _modeCards = new Dictionary<T480sProfile, Border>();
        private readonly Dictionary<T480sProfile, TextBlock> _modeMeasuredLabels = new Dictionary<T480sProfile, TextBlock>();
        private readonly Dictionary<T480sProfile, TextBlock> _modeTagLabels = new Dictionary<T480sProfile, TextBlock>();
        private readonly Dictionary<T480sProfile, Button> _modeApplyButtons = new Dictionary<T480sProfile, Button>();
        private CheckBox _chkAutoSwitchBattery;

        // RAM & Notification Controls
        private CheckBox _chkWorkingSet;
        private CheckBox _chkStandby;
        private CheckBox _chkStandbyLow;
        private CheckBox _chkModifiedPage;
        private CheckBox _chkCombinedPage;
        private CheckBox _chkSystemCache;
        private CheckBox _chkModifiedFile;
        private CheckBox _chkRegistryCache;
        private CheckBox _chkAutoClean;
        private CheckBox _chkSafeAutoClean;
        private TextBox _txtInterval;
        private TextBox _txtThreshold;
        private TextBox _txtExclusions;
        private CheckBox _chkNotifyAuto;
        private CheckBox _chkNotifyManual;
        private CheckBox _chkUseToast;
        private CheckBox _chkUseTrayBalloon;
        private TextBlock _txtLastCleanSummary;

        // CPU & UHD 620 Controls
        private ComboBox _cmbBoostMode;
        private Slider _sldEpp;
        private TextBlock _txtEppBadge;
        private TextBox _txtMinCpu;
        private TextBox _txtMaxCpu;
        private ComboBox _cmbUhdMode;
        private CheckBox _chkActiveCooling;
        private CheckBox _chkDpst;
        private TextBlock _txtDpstState;

        // ThrottleStop Controls
        private TextBox _txtTsPath;
        private TextBox _txtPl1;
        private TextBox _txtPl2;
        private TextBox _txtSstMin;
        private TextBox _txtSstMax;
        private TextBox _txtTsEpp;
        private CheckBox _chkSyncMmio;
        private CheckBox _chkClampPl;
        private CheckBox _chkAutoApplyStartup;

        // System Tweaks Controls
        private CheckBox _chkTelemetry;
        private CheckBox _chkSysMain;
        private CheckBox _chkPowerThrottling;
        private CheckBox _chkAutoStartWindows;
        private CheckBox _chkTcpNagle;
        private CheckBox _chkGameMode;

        // Health & Transparency Controls
        private TextBlock _txtHealthScore;
        private TextBlock _txtHealthAdvice;
        private TextBlock _txtBattHealth;
        private TextBlock _txtSsdHealth;
        private TextBlock _txtThermalHealth;
        private Border _thermalStatusPill;
        private TextBlock _txtThermalStatusBadge;
        private TextBlock _txtOsHealth;
        private StackPanel _serviceAuditPanel;
        private Border _battThreshCard;
        private CheckBox _chkBattThreshold;
        private TextBox _txtBattStartPct;
        private TextBox _txtBattStopPct;
        private TextBlock _txtBattThresholdInfo;
        private DateTime _lastBatteryCareAlert = DateTime.MinValue;
        private readonly ScreenTimeEngine _screenTime = new ScreenTimeEngine();
        private DateTime _lastScreenTimeSample = DateTime.Now;
        private CheckBox _chkScreenTimeEnabled;
        private TextBlock _txtActSummary7d;
        private TextBlock _txtActTodayTotal;
        private TextBlock _txtActDominant;
        private TextBlock _txtActPowerRatio;
        private TextBlock _txtActCurrentApp;
        private StackPanel _actCategoryBarsPanel;
        private StackPanel _actTopAppsPanel;

        // Gemini AI Advisor & Update Notifier
        private Border _updateBanner;
        private TextBlock _txtUpdateBanner;
        private string _latestReleaseUrl = UpdateChecker.ReleasesPageUrl;
        private PasswordBox _txtGeminiKey;
        private TextBlock _txtAiResult;
        private Border _aiStructuredCard;
        private TextBlock _txtAiMode;
        private TextBlock _txtAiTdp;
        private TextBlock _txtAiEpp;
        private TextBlock _txtAiRam;
        private TextBlock _txtAiReasoning;
        private StackPanel _aiNotesPanel;
        private Button _btnApplyAi;
        private AiPresetRecommendation _latestAiRec;

        // Activity Log (Collapsible)
        private TextBox _txtLog;
        private TextBlock _txtLogLatest;
        private RowDefinition _logRow;
        private bool _logExpanded = false;

        // Tour Guide Highlight Mode & Beginner Helpers
        private Grid _windowLayerHost;
        private Border _tourCpuCard;
        private UniformGrid _tourModeGrid;
        private Button _tourBtnTopClean;
        private Button _tourBtnAutoSetup;
        private Grid _tourOverlay;
        private Path _tourBackdrop;
        private Canvas _tourCanvas;
        private Border _tourHighlightRing;
        private Border _tourCard;
        private TextBlock _txtTourStep;
        private TextBlock _txtTourTitle;
        private TextBlock _txtTourBody;
        private Button _btnTourPrev;
        private Button _btnTourNext;
        private int _tourStepIndex = 0;

        public MainWindow()
        {
            _settings = AppSettings.Load();
            if (!string.IsNullOrEmpty(_settings.ThrottleStopPath))
                _throttleStop.ExecutablePath = _settings.ThrottleStopPath;

            _hardware = HardwareProfiler.Detect();
            _cpuMonitor.Sample();

            Resources.MergedDictionaries.Add(ModernTheme.CreateResources());
            BuildWindow();
            LoadSettingsToUi();
            SetupTray();
            StartMonitor();
            SwitchPage(0);
            RefreshHealthReportAsync(false);
            CheckForUpdateAsync();
            StartupThrottleStopCheckAsync();

            if (!_settings.HasCompletedTour)
            {
                Dispatcher.BeginInvoke(new Action(delegate { StartTour(0); }),
                    System.Windows.Threading.DispatcherPriority.Loaded);
            }

            Log(string.Format("ATunnerCode aktif. Terdeteksi: {0} {1} | {2} ({3}C/{4}T) | {5} | RAM {6:0.0} GB {7} MHz.",
                _hardware.Manufacturer, _hardware.Model, _hardware.CpuName,
                _hardware.PhysicalCores, _hardware.LogicalProcessors,
                _hardware.GpuSummary, _hardware.TotalRamGb, _hardware.RamSpeedMhz));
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

        private void BuildWindow()
        {
            Title = "ATunnerCode — Hardware & RAM Optimizer";
            Width = 1140;
            Height = 800;
            MinWidth = 980;
            MinHeight = 680;
            WindowStartupLocation = WindowStartupLocation.CenterScreen;
            Background = ModernTheme.BgCanvas;
            Foreground = ModernTheme.TextPrimary;
            FontFamily = new FontFamily("Segoe UI Variable Text, Bahnschrift, Segoe UI");
            UseLayoutRounding = true;
            SnapsToDevicePixels = true;

            try
            {
                string exe = System.Reflection.Assembly.GetExecutingAssembly().Location;
                var iconHandle = Drawing.Icon.ExtractAssociatedIcon(exe);
                if (iconHandle != null)
                {
                    Icon = Imaging.CreateBitmapSourceFromHIcon(
                        iconHandle.Handle, Int32Rect.Empty,
                        System.Windows.Media.Imaging.BitmapSizeOptions.FromEmptyOptions());
                }
            }
            catch { }

            var root = new Grid();
            root.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(196) });
            root.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });

            var sidebar = BuildSidebar();
            Grid.SetColumn(sidebar, 0);
            root.Children.Add(sidebar);

            var rightShell = new Grid();
            rightShell.RowDefinitions.Add(new RowDefinition { Height = new GridLength(48) });
            rightShell.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            rightShell.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
            _logRow = new RowDefinition { Height = new GridLength(36) };
            rightShell.RowDefinitions.Add(_logRow);

            var topBar = BuildTopBar();
            Grid.SetRow(topBar, 0);
            rightShell.Children.Add(topBar);

            var progressBar = BuildProgressBanner();
            Grid.SetRow(progressBar, 1);
            rightShell.Children.Add(progressBar);

            var scroll = new ScrollViewer
            {
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
                Padding = new Thickness(22, 14, 22, 14)
            };
            var pageHost = new Grid();
            _pages.Add(BuildDashboardPage());
            _pages.Add(BuildMemoryPage());
            _pages.Add(BuildCpuGpuPage());
            _pages.Add(BuildThrottleStopPage());
            _pages.Add(BuildTweaksPage());
            _pages.Add(BuildHealthPage());
            _pages.Add(BuildActivityPage());

            foreach (var p in _pages)
            {
                p.Visibility = Visibility.Collapsed;
                pageHost.Children.Add(p);
            }
            scroll.Content = pageHost;
            Grid.SetRow(scroll, 2);
            rightShell.Children.Add(scroll);

            var logDrawer = BuildLogDrawer();
            Grid.SetRow(logDrawer, 3);
            rightShell.Children.Add(logDrawer);

            Grid.SetColumn(rightShell, 1);
            root.Children.Add(rightShell);

            _windowLayerHost = new Grid();
            _windowLayerHost.Children.Add(root);
            _windowLayerHost.Children.Add(BuildTourOverlay());
            _windowLayerHost.SizeChanged += delegate
            {
                if (_tourOverlay != null && _tourOverlay.Visibility == Visibility.Visible)
                    PositionTourStep(_tourStepIndex);
            };
            Content = _windowLayerHost;
        }

        private UIElement BuildProgressBanner()
        {
            _progressCard = new Border
            {
                Background = ModernTheme.BrushFromHex("#15202E"),
                BorderBrush = ModernTheme.BrushFromHex("#233E61"),
                BorderThickness = new Thickness(0, 0, 0, 1),
                Padding = new Thickness(28, 10, 28, 12),
                Visibility = Visibility.Collapsed
            };

            var st = new StackPanel();
            var top = new Grid { Margin = new Thickness(0, 0, 0, 7) };
            top.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(24) });
            top.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            top.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            _spinnerRotate = new RotateTransform(0);
            var spinner = new Path
            {
                Width = 16,
                Height = 16,
                Stroke = ModernTheme.AccentBlue,
                StrokeThickness = 2.2,
                StrokeStartLineCap = PenLineCap.Round,
                Data = Geometry.Parse("M 8,1 A 7,7 0 1 1 1,8"),
                RenderTransformOrigin = new Point(0.5, 0.5),
                RenderTransform = _spinnerRotate,
                VerticalAlignment = VerticalAlignment.Center,
                HorizontalAlignment = HorizontalAlignment.Left
            };
            Grid.SetColumn(spinner, 0);

            _txtProgressTitle = new TextBlock
            {
                Text = "Memproses...",
                FontSize = 12.5,
                FontWeight = FontWeights.SemiBold,
                Foreground = ModernTheme.TextPrimary,
                VerticalAlignment = VerticalAlignment.Center
            };
            Grid.SetColumn(_txtProgressTitle, 1);

            _txtProgressPct = new TextBlock
            {
                Text = "0%",
                FontSize = 12.5,
                FontWeight = FontWeights.Bold,
                Foreground = ModernTheme.AccentBlue,
                VerticalAlignment = VerticalAlignment.Center
            };
            Grid.SetColumn(_txtProgressPct, 2);

            top.Children.Add(spinner);
            top.Children.Add(_txtProgressTitle);
            top.Children.Add(_txtProgressPct);

            _progressTrack = new Grid { Height = 6 };
            _progressTrack.Children.Add(new Border
            {
                Background = ModernTheme.BgInput,
                CornerRadius = new CornerRadius(3)
            });
            _progressFill = new Border
            {
                Background = ModernTheme.AccentBlue,
                CornerRadius = new CornerRadius(3),
                HorizontalAlignment = HorizontalAlignment.Left,
                Width = 0
            };
            _progressTrack.Children.Add(_progressFill);

            st.Children.Add(top);
            st.Children.Add(_progressTrack);
            _progressCard.Child = st;
            return _progressCard;
        }

        private void BeginProgressUi(string initialMessage, SolidColorBrush accent)
        {
            _progressFill.Background = accent;
            _txtProgressPct.Foreground = accent;
            _progressCard.Visibility = Visibility.Visible;
            UpdateProgressUi(5, initialMessage);

            var spinAnim = new DoubleAnimation(0, 360, TimeSpan.FromMilliseconds(900))
            {
                RepeatBehavior = RepeatBehavior.Forever
            };
            _spinnerRotate.BeginAnimation(RotateTransform.AngleProperty, spinAnim);
        }

        private void UpdateProgressUi(int percent, string message)
        {
            percent = Math.Max(0, Math.Min(100, percent));
            _txtProgressTitle.Text = message;
            _txtProgressPct.Text = percent + "%";

            double trackW = _progressTrack.ActualWidth > 0 ? _progressTrack.ActualWidth : 740;
            double targetW = trackW * (percent / 100.0);
            var anim = new DoubleAnimation(targetW, TimeSpan.FromMilliseconds(200))
            {
                EasingFunction = new CubicEase { EasingMode = EasingMode.EaseOut }
            };
            _progressFill.BeginAnimation(FrameworkElement.WidthProperty, anim);
        }

        private void EndProgressUi(string doneMessage, SolidColorBrush accent)
        {
            _spinnerRotate.BeginAnimation(RotateTransform.AngleProperty, null);
            _progressFill.Background = accent;
            _txtProgressPct.Foreground = accent;
            UpdateProgressUi(100, doneMessage);

            var hideTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(1800) };
            hideTimer.Tick += delegate
            {
                hideTimer.Stop();
                if (!_isBusy)
                    _progressCard.Visibility = Visibility.Collapsed;
            };
            hideTimer.Start();
        }

        private void RunBackgroundTask(string startText, SolidColorBrush accent, Func<Action<int, string>, string> work, Action onCompleteUi = null)
        {
            if (_isBusy)
            {
                Log("Proses lain sedang berjalan, harap tunggu sebentar...");
                return;
            }
            _isBusy = true;
            BeginProgressUi(startText, accent);

            ThreadPool.QueueUserWorkItem(delegate
            {
                string finalMsg = "Selesai!";
                try
                {
                    Action<int, string> report = delegate(int pct, string stepMsg)
                    {
                        Dispatcher.BeginInvoke(new Action(delegate
                        {
                            UpdateProgressUi(pct, stepMsg);
                        }));
                    };
                    finalMsg = work(report);
                }
                catch (Exception ex)
                {
                    finalMsg = "Gagal: " + ex.Message;
                }
                finally
                {
                    Dispatcher.BeginInvoke(new Action(delegate
                    {
                        _isBusy = false;
                        if (onCompleteUi != null) onCompleteUi();
                        EndProgressUi(finalMsg, ModernTheme.AccentGreen);
                    }));
                }
            });
        }

        private UIElement BuildSidebar()
        {
            var outer = new Border
            {
                Background = ModernTheme.BgSidebar,
                BorderBrush = ModernTheme.BorderSubtle,
                BorderThickness = new Thickness(0, 0, 1, 0)
            };

            var dock = new DockPanel();

            var brand = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                Margin = new Thickness(14, 16, 14, 14),
                ToolTip = "ATunnerCode — Clean Slate Laptop Suite"
            };
            brand.Children.Add(UiIcons.CreateBrandLogo(32));
            var brandTxt = new StackPanel { Margin = new Thickness(10, 0, 0, 0), VerticalAlignment = VerticalAlignment.Center };
            brandTxt.Children.Add(new TextBlock { Text = "ATunnerCode", FontSize = 14, FontWeight = FontWeights.Bold, Foreground = ModernTheme.TextPrimary });
            brandTxt.Children.Add(new TextBlock { Text = "Laptop Suite", FontSize = 10.5, Foreground = ModernTheme.TextMuted });
            brand.Children.Add(brandTxt);
            DockPanel.SetDock(brand, Dock.Top);
            dock.Children.Add(brand);

            var bottomCard = new Border
            {
                Margin = new Thickness(10, 8, 10, 12),
                Padding = new Thickness(10),
                Background = ModernTheme.BgCard,
                BorderBrush = ModernTheme.BorderSubtle,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(10)
            };
            var bStack = new StackPanel();
            var ramRow = new Grid();
            ramRow.Children.Add(new TextBlock { Text = "RAM", FontSize = 11.5, FontWeight = FontWeights.SemiBold, Foreground = ModernTheme.TextSecondary, HorizontalAlignment = HorizontalAlignment.Left });
            _txtSideRamPct = new TextBlock
            {
                Text = "--%",
                FontSize = 12,
                FontWeight = FontWeights.Bold,
                Foreground = ModernTheme.AccentGreen,
                HorizontalAlignment = HorizontalAlignment.Right
            };
            ModernTheme.SetTabular(_txtSideRamPct);
            ramRow.Children.Add(_txtSideRamPct);

            _txtSideRamDetail = new TextBlock
            {
                Text = "-- / -- GB",
                FontSize = 10.8,
                Foreground = ModernTheme.TextMuted,
                Margin = new Thickness(0, 2, 0, 6)
            };
            ModernTheme.SetTabular(_txtSideRamDetail);

            _sideRamTrack = new Grid { Height = 5, Margin = new Thickness(0, 0, 0, 9) };
            _sideRamTrack.Children.Add(new Border { Background = ModernTheme.BgInput, CornerRadius = new CornerRadius(2.5) });
            _sideRamFill = new Border { Background = ModernTheme.AccentGreen, CornerRadius = new CornerRadius(2.5), HorizontalAlignment = HorizontalAlignment.Left, Width = 0 };
            _sideRamTrack.Children.Add(_sideRamFill);

            var btnClean = CreateButton("Bersihkan RAM", ModernTheme.AccentVolt, ModernTheme.AccentVolt);
            btnClean.Padding = new Thickness(8, 5, 8, 5);
            btnClean.FontSize = 11.5;
            btnClean.ToolTip = "Bersihkan RAM Sekarang";
            btnClean.Click += delegate { RunMemoryCleanAsync("Manual"); };

            bStack.Children.Add(ramRow);
            bStack.Children.Add(_txtSideRamDetail);
            bStack.Children.Add(_sideRamTrack);
            bStack.Children.Add(btnClean);
            bottomCard.Child = bStack;
            DockPanel.SetDock(bottomCard, Dock.Bottom);
            dock.Children.Add(bottomCard);

            var navList = new StackPanel { Margin = new Thickness(10, 2, 10, 4) };
            navList.Children.Add(CreateNavItem(0, UiIcons.Dashboard, "Dashboard", "Grafik CPU & mode cepat"));
            navList.Children.Add(CreateNavItem(1, UiIcons.Memory, "Pembersih RAM", "Auto-clean & notifikasi"));
            navList.Children.Add(CreateNavItem(2, UiIcons.Cpu, "CPU & Layar", "Frekuensi, suhu & layar"));
            navList.Children.Add(CreateNavItem(3, UiIcons.Bolt, "Power & Boost", "ThrottleStop & Boost"));
            navList.Children.Add(CreateNavItem(4, UiIcons.Sliders, "Optimasi OS", "Service & latensi net"));
            navList.Children.Add(CreateNavItem(5, UiIcons.Shield, "Kesehatan", "Repasta, baterai & SSD"));
            navList.Children.Add(CreateNavItem(6, UiIcons.Activity, "Activity & AI", "Screen time & Gemini AI"));

            dock.Children.Add(navList);
            outer.Child = dock;
            return outer;
        }

        private Border CreateNavItem(int index, string iconData, string title, string subtitle)
        {
            var border = new Border
            {
                CornerRadius = new CornerRadius(8),
                Padding = new Thickness(10, 9, 10, 9),
                Margin = new Thickness(0, 0, 0, 4),
                BorderThickness = new Thickness(1),
                BorderBrush = Brushes.Transparent,
                Background = Brushes.Transparent,
                Cursor = System.Windows.Input.Cursors.Hand,
                ToolTip = string.Format("{0} — {1}", title, subtitle),
                Tag = index
            };

            var row = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
            var icon = UiIcons.CreateIcon(iconData, ModernTheme.TextSecondary, 16);
            icon.VerticalAlignment = VerticalAlignment.Center;
            icon.Margin = new Thickness(0, 0, 10, 0);
            row.Children.Add(icon);
            row.Children.Add(new TextBlock
            {
                Text = title,
                FontSize = 12.5,
                FontWeight = FontWeights.SemiBold,
                Foreground = ModernTheme.TextSecondary,
                VerticalAlignment = VerticalAlignment.Center
            });
            border.Child = row;

            border.MouseEnter += delegate
            {
                if (_activePageIndex != index)
                    border.Background = ModernTheme.BgCard;
            };
            border.MouseLeave += delegate
            {
                if (_activePageIndex != index)
                    border.Background = Brushes.Transparent;
            };
            border.MouseLeftButtonUp += delegate { SwitchPage(index); };

            _navItems.Add(border);
            return border;
        }

        private void SwitchPage(int index)
        {
            _activePageIndex = index;
            for (int i = 0; i < _pages.Count; i++)
                _pages[i].Visibility = (i == index) ? Visibility.Visible : Visibility.Collapsed;

            for (int i = 0; i < _navItems.Count; i++)
            {
                bool active = (i == index);
                _navItems[i].Background = active ? ModernTheme.BgCardElevated : Brushes.Transparent;
                _navItems[i].BorderBrush = active ? ModernTheme.AccentVolt : Brushes.Transparent;
                var row = (StackPanel)_navItems[i].Child;
                var icon = (Path)row.Children[0];
                var lbl = (TextBlock)row.Children[1];
                icon.Stroke = active ? ModernTheme.AccentVolt : ModernTheme.TextSecondary;
                lbl.Foreground = active ? ModernTheme.TextPrimary : ModernTheme.TextSecondary;
            }
        }

        private UIElement BuildTopBar()
        {
            var border = new Border
            {
                Background = ModernTheme.BgSidebar,
                BorderBrush = ModernTheme.BorderSubtle,
                BorderThickness = new Thickness(0, 0, 0, 1),
                Padding = new Thickness(22, 0, 22, 0)
            };

            var grid = new Grid();
            var chips = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
            chips.Children.Add(CreateHwChip(_hardware.Model));
            string shortCpu = _hardware.CpuName.Replace("Intel(R) Core(TM) ", "").Replace(" CPU @ 1.90GHz", "").Trim();
            chips.Children.Add(CreateHwChip(string.Format("{0} ({1}C/{2}T)", shortCpu, _hardware.PhysicalCores, _hardware.LogicalProcessors)));
            chips.Children.Add(CreateHwChip(_hardware.GpuSummary.Replace("Intel(R) ", "")));
            chips.Children.Add(CreateHwChip(string.Format("{0:0.0} GB @ {1} MHz", _hardware.TotalRamGb, _hardware.RamSpeedMhz)));
            grid.Children.Add(chips);

            var rightBar = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                HorizontalAlignment = HorizontalAlignment.Right,
                VerticalAlignment = VerticalAlignment.Center
            };

            var btnTour = CreateButton("? Panduan", ModernTheme.BgCard, ModernTheme.BorderHover);
            btnTour.Padding = new Thickness(10, 4, 10, 4);
            btnTour.FontSize = 11.5;
            btnTour.Margin = new Thickness(0, 0, 8, 0);
            btnTour.ToolTip = "Buka Tour Guide interaktif untuk memahami fungsi tombol di ATunnerCode.";
            btnTour.Click += delegate { StartTour(0); };
            rightBar.Children.Add(btnTour);

            _tourBtnTopClean = CreateButton("Bersihkan RAM", ModernTheme.AccentVolt, ModernTheme.AccentVolt);
            _tourBtnTopClean.Padding = new Thickness(12, 4, 12, 4);
            _tourBtnTopClean.FontSize = 11.5;
            _tourBtnTopClean.Margin = new Thickness(0, 0, 8, 0);
            _tourBtnTopClean.ToolTip = "Membuang tumpukan memori sampah Windows secara instan tanpa menutup aplikasi yang sedang Anda buka.";
            _tourBtnTopClean.Click += delegate { RunMemoryCleanAsync("Manual"); };
            rightBar.Children.Add(_tourBtnTopClean);

            var badge = new Border
            {
                Background = ModernTheme.BrushFromHex("#0F241B"),
                BorderBrush = ModernTheme.BrushFromHex("#1D4D37"),
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(12),
                Padding = new Thickness(10, 4, 10, 4),
                VerticalAlignment = VerticalAlignment.Center
            };
            var badgeStack = new StackPanel { Orientation = Orientation.Horizontal };
            badgeStack.Children.Add(new Ellipse
            {
                Width = 7,
                Height = 7,
                Fill = ModernTheme.AccentGreen,
                Margin = new Thickness(0, 0, 6, 0),
                VerticalAlignment = VerticalAlignment.Center
            });
            badgeStack.Children.Add(new TextBlock
            {
                Text = "LIVE",
                FontSize = 11,
                FontWeight = FontWeights.Bold,
                Foreground = ModernTheme.AccentGreen
            });
            badge.Child = badgeStack;
            rightBar.Children.Add(badge);
            grid.Children.Add(rightBar);

            border.Child = grid;
            return border;
        }

        private Border CreateHwChip(string text)
        {
            return new Border
            {
                Background = ModernTheme.BgCard,
                BorderBrush = ModernTheme.BorderSubtle,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(6),
                Padding = new Thickness(9, 4, 9, 4),
                Margin = new Thickness(0, 0, 8, 0),
                Child = new TextBlock
                {
                    Text = text,
                    FontSize = 11.5,
                    Foreground = ModernTheme.TextSecondary,
                    FontWeight = FontWeights.Medium
                }
            };
        }

        private UIElement BuildLogDrawer()
        {
            var border = new Border
            {
                Background = ModernTheme.BgSidebar,
                BorderBrush = ModernTheme.BorderSubtle,
                BorderThickness = new Thickness(0, 1, 0, 0),
                Padding = new Thickness(22, 6, 22, 6)
            };

            var dock = new DockPanel();
            var header = new Grid();
            header.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            header.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            _txtLogLatest = new TextBlock
            {
                Text = "Siap — memantau sistem di background.",
                FontSize = 11.2,
                Foreground = ModernTheme.TextSecondary,
                TextTrimming = TextTrimming.CharacterEllipsis,
                VerticalAlignment = VerticalAlignment.Center
            };
            Grid.SetColumn(_txtLogLatest, 0);
            header.Children.Add(_txtLogLatest);

            var rightBtns = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
            var btnToggle = new TextBlock
            {
                Text = "Tampilkan Log",
                FontSize = 11.2,
                FontWeight = FontWeights.SemiBold,
                Foreground = ModernTheme.AccentBlue,
                Cursor = System.Windows.Input.Cursors.Hand,
                Margin = new Thickness(12, 0, 12, 0)
            };
            var btnClear = new TextBlock
            {
                Text = "Bersihkan",
                FontSize = 11.2,
                Foreground = ModernTheme.TextMuted,
                Cursor = System.Windows.Input.Cursors.Hand
            };
            btnClear.MouseLeftButtonUp += delegate { _txtLog.Clear(); };
            rightBtns.Children.Add(btnToggle);
            rightBtns.Children.Add(btnClear);
            Grid.SetColumn(rightBtns, 1);
            header.Children.Add(rightBtns);

            DockPanel.SetDock(header, Dock.Top);
            dock.Children.Add(header);

            _txtLog = new TextBox
            {
                IsReadOnly = true,
                TextWrapping = TextWrapping.Wrap,
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                FontFamily = new FontFamily("Consolas"),
                FontSize = 11,
                Foreground = ModernTheme.TextSecondary,
                Background = ModernTheme.BgInput,
                Padding = new Thickness(10, 6, 10, 6),
                Margin = new Thickness(0, 6, 0, 0),
                Visibility = Visibility.Collapsed
            };
            dock.Children.Add(_txtLog);

            btnToggle.MouseLeftButtonUp += delegate
            {
                _logExpanded = !_logExpanded;
                _txtLog.Visibility = _logExpanded ? Visibility.Visible : Visibility.Collapsed;
                _logRow.Height = new GridLength(_logExpanded ? 118 : 36);
                btnToggle.Text = _logExpanded ? "Sembunyikan Log" : "Tampilkan Log";
            };

            border.Child = dock;
            return border;
        }

        // ==================== PAGE 1: DASHBOARD ====================
        private UIElement BuildDashboardPage()
        {
            var stack = new StackPanel();

            // In-App GitHub Release Update Banner (hidden unless newer release found)
            _updateBanner = new Border
            {
                Background = ModernTheme.BrushFromHex("#10222E"),
                BorderBrush = ModernTheme.AccentBlue,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(8),
                Padding = new Thickness(14, 9, 14, 9),
                Margin = new Thickness(0, 0, 0, 12),
                Visibility = Visibility.Collapsed
            };
            var upGrid = new Grid();
            _txtUpdateBanner = new TextBlock
            {
                Text = "Versi baru ATunnerCode tersedia di GitHub Releases.",
                FontSize = 12,
                FontWeight = FontWeights.SemiBold,
                Foreground = ModernTheme.TextPrimary,
                VerticalAlignment = VerticalAlignment.Center
            };
            var btnUp = CreateButton("Download Update (GitHub)", ModernTheme.AccentVolt, ModernTheme.AccentVolt);
            btnUp.Padding = new Thickness(12, 5, 12, 5);
            btnUp.FontSize = 11.5;
            btnUp.HorizontalAlignment = HorizontalAlignment.Right;
            btnUp.Click += delegate
            {
                try { System.Diagnostics.Process.Start(_latestReleaseUrl); }
                catch { }
            };
            upGrid.Children.Add(_txtUpdateBanner);
            upGrid.Children.Add(btnUp);
            _updateBanner.Child = upGrid;
            stack.Children.Add(_updateBanner);

            var dashHeaderGrid = new Grid { Margin = new Thickness(0, 0, 0, 12) };
            dashHeaderGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            dashHeaderGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var dashHeader = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
            dashHeader.Children.Add(new TextBlock
            {
                Text = "Pitwall Telemetry & Preset",
                FontSize = 18.5,
                FontWeight = FontWeights.Bold,
                Foreground = ModernTheme.TextPrimary
            });
            dashHeader.Children.Add(new TextBlock
            {
                Text = string.Format("Platform: {0}  •  Kontrol daya & memori real-time", _hardware.PlatformClass),
                FontSize = 11.5,
                Foreground = ModernTheme.TextSecondary,
                Margin = new Thickness(0, 2, 0, 0)
            });
            Grid.SetColumn(dashHeader, 0);
            dashHeaderGrid.Children.Add(dashHeader);

            _tourBtnAutoSetup = CreateButton("Auto-Setup Aman (1-Klik Pemula)", ModernTheme.BgCardElevated, ModernTheme.AccentGreen);
            _tourBtnAutoSetup.Foreground = ModernTheme.AccentGreen;
            _tourBtnAutoSetup.Padding = new Thickness(13, 7, 13, 7);
            _tourBtnAutoSetup.FontSize = 11.5;
            _tourBtnAutoSetup.VerticalAlignment = VerticalAlignment.Center;
            _tourBtnAutoSetup.ToolTip = "Cocok untuk pemula! Otomatis memilih mode Harian Seimbang, menyalakan Auto-Clean RAM aman SSD, Battery Care 25%–80%, dan Screen Time lokal.";
            _tourBtnAutoSetup.Click += delegate { RunSafeAutoSetup(); };
            Grid.SetColumn(_tourBtnAutoSetup, 1);
            dashHeaderGrid.Children.Add(_tourBtnAutoSetup);

            stack.Children.Add(dashHeaderGrid);

            // 1. Hero Pitwall Telemetry Split (Left 1.65*: CPU Oscilloscope | Right 1*: Stacked Readouts)
            var heroGrid = new Grid { Margin = new Thickness(0, 0, 0, 12) };
            heroGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1.65, GridUnitType.Star) });
            heroGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1.0, GridUnitType.Star) });

            _tourCpuCard = BuildCpuGraphCard();
            _tourCpuCard.Margin = new Thickness(0, 0, 10, 0);
            _tourCpuCard.ToolTip = "Grafik langsung kerja prosesor (Load %), kecepatan (GHz), dan suhu laptop (°C).";
            Grid.SetColumn(_tourCpuCard, 0);
            heroGrid.Children.Add(_tourCpuCard);

            var rightStack = new UniformGrid { Columns = 1, Rows = 3 };

            _txtDashRamBig = new TextBlock { Text = "-- / -- GB", FontSize = 15, FontWeight = FontWeights.Bold, Foreground = ModernTheme.AccentGreen };
            ModernTheme.SetTabular(_txtDashRamBig);
            _txtDashRamSub = new TextBlock { Text = "Memuat status memori...", FontSize = 11, Foreground = ModernTheme.TextSecondary, Margin = new Thickness(0, 2, 0, 5) };
            _dashRamTrack = new Grid { Height = 4 };
            _dashRamTrack.Children.Add(new Border { Background = ModernTheme.BgInput, CornerRadius = new CornerRadius(2) });
            _dashRamFill = new Border { Background = ModernTheme.AccentGreen, CornerRadius = new CornerRadius(2), HorizontalAlignment = HorizontalAlignment.Left, Width = 0 };
            _dashRamTrack.Children.Add(_dashRamFill);
            var ramCard = CreateMetricCard("Kondisi RAM", _txtDashRamBig, _txtDashRamSub, new Thickness(0, 0, 0, 6));
            ramCard.Padding = new Thickness(12, 8, 12, 8);
            ((StackPanel)ramCard.Child).Children.Add(_dashRamTrack);
            rightStack.Children.Add(ramCard);

            _txtDashPowerBig = new TextBlock { Text = "Mendeteksi...", FontSize = 14.5, FontWeight = FontWeights.Bold, Foreground = ModernTheme.AccentVolt, TextTrimming = TextTrimming.CharacterEllipsis };
            _txtDashPowerSub = new TextBlock { Text = "Membaca pengaturan power...", FontSize = 10.8, Foreground = ModernTheme.TextSecondary, Margin = new Thickness(0, 2, 0, 0), TextTrimming = TextTrimming.CharacterEllipsis };
            var powerCard = CreateMetricCard("Power Plan Aktif", _txtDashPowerBig, _txtDashPowerSub, new Thickness(0, 0, 0, 6));
            powerCard.Padding = new Thickness(12, 8, 12, 8);
            rightStack.Children.Add(powerCard);

            _txtDashAutoBig = new TextBlock { Text = "Aktif", FontSize = 14.5, FontWeight = FontWeights.Bold, Foreground = ModernTheme.AccentAmber };
            _txtDashAutoSub = new TextBlock { Text = "Menunggu threshold...", FontSize = 10.8, Foreground = ModernTheme.TextSecondary, Margin = new Thickness(0, 2, 0, 0), TextTrimming = TextTrimming.CharacterEllipsis };
            var autoCard = CreateMetricCard("Auto-Cleaner & Notif", _txtDashAutoBig, _txtDashAutoSub, new Thickness(0, 0, 0, 0));
            autoCard.Padding = new Thickness(12, 8, 12, 8);
            rightStack.Children.Add(autoCard);

            Grid.SetColumn(rightStack, 1);
            heroGrid.Children.Add(rightStack);
            stack.Children.Add(heroGrid);

            // 2. Compact 2x2 Preset Matrix
            stack.Children.Add(new TextBlock
            {
                Text = "Mode Performa & Perbandingan CPU",
                FontSize = 13.5,
                FontWeight = FontWeights.SemiBold,
                Foreground = ModernTheme.TextPrimary,
                Margin = new Thickness(0, 0, 0, 8)
            });

            int e1, e2, b1, b2, p1, p2, o1, o2, dummyMin, dummyMax, dummyEpp, dummyWin;
            bool eCust = PowerTuner.GetEffectivePresetSpecs(_hardware, T480sProfile.BatteryEco, _settings, out e1, out e2, out dummyMin, out dummyMax, out dummyEpp, out dummyWin);
            bool bCust = PowerTuner.GetEffectivePresetSpecs(_hardware, T480sProfile.BalancedDaily, _settings, out b1, out b2, out dummyMin, out dummyMax, out dummyEpp, out dummyWin);
            bool pCust = PowerTuner.GetEffectivePresetSpecs(_hardware, T480sProfile.PerformanceGaming, _settings, out p1, out p2, out dummyMin, out dummyMax, out dummyEpp, out dummyWin);
            bool oCust = PowerTuner.GetEffectivePresetSpecs(_hardware, T480sProfile.OverclockSustained, _settings, out o1, out o2, out dummyMin, out dummyMax, out dummyEpp, out dummyWin);

            _tourModeGrid = new UniformGrid { Columns = 2, Margin = new Thickness(0, 0, 0, 14) };
            _tourModeGrid.ToolTip = "Pilih mode daya sesuai aktivitas. PL1/PL2 = batas tenaga prosesor (Watt); EPP = seberapa cepat CPU merespons (0 = paling ngebut, 168+ = hemat baterai).";
            _tourModeGrid.Children.Add(CreateModeCard(
                T480sProfile.BatteryEco,
                UiIcons.Battery, string.Format("{0}{1}W/{2}W", eCust ? "Custom " : "Quiet ", e1, e2), ModernTheme.AccentGreen,
                "Hemat Baterai (Quiet)",
                string.Format("PL1 {0}W / PL2 {1}W • WinEPP 66 • Kipas senyap & suhu adem.", e1, e2),
                string.Format("Terapkan Hemat ({0}W/{1}W)", e1, e2),
                0.45, 0.95,
                new Thickness(0, 0, 8, 12)));

            _tourModeGrid.Children.Add(CreateModeCard(
                T480sProfile.BalancedDaily,
                UiIcons.Balance, string.Format("{0}{1}W/{2}W", bCust ? "Custom " : "Sweet ", b1, b2), ModernTheme.AccentBlue,
                "Harian Seimbang",
                string.Format("PL1 {0}W / PL2 {1}W • WinEPP 35 • Kerja, browsing & coding mulus.", b1, b2),
                string.Format("Terapkan Seimbang ({0}W/{1}W)", b1, b2),
                0.72, 0.72,
                new Thickness(8, 0, 0, 12)));

            _tourModeGrid.Children.Add(CreateModeCard(
                T480sProfile.PerformanceGaming,
                UiIcons.Spark, string.Format("{0}{1}W/{2}W", pCust ? "Custom " : "Turbo ", p1, p2), ModernTheme.AccentAmber,
                "Performa / Gaming",
                string.Format("PL1 {0}W / PL2 {1}W • EPP 0 • iGPU Max & Active Cooling.", p1, p2),
                string.Format("Terapkan Performa ({0}W/{1}W)", p1, p2),
                0.88, 0.40,
                new Thickness(0, 0, 8, 0)));

            _tourModeGrid.Children.Add(CreateModeCard(
                T480sProfile.OverclockSustained,
                UiIcons.Bolt, string.Format("{0}{1}W/{2}W", oCust ? "Custom " : "OC ", o1, o2), ModernTheme.AccentRed,
                "Overclock Performa (Cooler Optimal)",
                string.Format("PL1 {0}W / PL2 {1}W • Min/Max 100% • EPP 0 & ASPM Off.", o1, o2),
                string.Format("Aktifkan Overclock ({0}W/{1}W)", o1, o2),
                1.00, 0.20,
                new Thickness(8, 0, 0, 0)));

            stack.Children.Add(_tourModeGrid);

            // AC/DC Battery Protection Bar
            var battCareCard = new Border
            {
                Background = ModernTheme.BgCard,
                BorderBrush = ModernTheme.BorderSubtle,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(10),
                Padding = new Thickness(18, 12, 18, 12),
                Margin = new Thickness(0, 0, 0, 12)
            };
            var bcStack = (StackPanel)(battCareCard.Child = new StackPanel());
            _chkAutoSwitchBattery = CreateToggleRow(bcStack,
                "Otomatis Hemat Baterai Saat Charger Dicabut (AC <-> DC)",
                "Menjaga keawetan baterai: otomatis beralih ke Hemat Baterai ketika charger dicabut, dan kembali ke mode kerja saat charger dicolok lagi.",
                true);
            _chkAutoSwitchBattery.IsChecked = _settings.AutoSwitchOnBattery;
            _chkAutoSwitchBattery.Click += delegate
            {
                _settings.AutoSwitchOnBattery = _chkAutoSwitchBattery.IsChecked == true;
                _settings.Save();
                Log("Auto-Switch AC/DC saat cabut charger: " + (_settings.AutoSwitchOnBattery ? "Aktif" : "Nonaktif"));
            };
            stack.Children.Add(battCareCard);

            var quickCard = new Border
            {
                Background = ModernTheme.BgCard,
                BorderBrush = ModernTheme.BorderSubtle,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(10),
                Padding = new Thickness(18, 14, 18, 14)
            };
            var qGrid = new Grid();
            qGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            qGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var qText = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 16, 0) };
            qText.Children.Add(new TextBlock
            {
                Text = "Optimasi Instan 1-Klik",
                FontSize = 14,
                FontWeight = FontWeights.SemiBold,
                Foreground = ModernTheme.TextPrimary
            });
            qText.Children.Add(new TextBlock
            {
                Text = "Langsung bersihkan tumpukan cache RAM dan aktifkan Mode Harian Seimbang dengan satu klik.",
                FontSize = 12,
                Foreground = ModernTheme.TextSecondary,
                TextWrapping = TextWrapping.Wrap,
                Margin = new Thickness(0, 3, 0, 0)
            });
            Grid.SetColumn(qText, 0);

            var btnQuick = CreateButton("Optimasi Cepat Sekarang", ModernTheme.AccentRed, ModernTheme.AccentRed);
            btnQuick.Padding = new Thickness(18, 10, 18, 10);
            btnQuick.VerticalAlignment = VerticalAlignment.Center;
            btnQuick.Click += delegate { RunQuickOptimizeAsync(); };
            Grid.SetColumn(btnQuick, 1);

            qGrid.Children.Add(qText);
            qGrid.Children.Add(btnQuick);
            quickCard.Child = qGrid;
            stack.Children.Add(quickCard);

            return stack;
        }

        private Border BuildCpuGraphCard()
        {
            var card = new Border
            {
                Background = ModernTheme.BgCard,
                BorderBrush = ModernTheme.BorderSubtle,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(10),
                Padding = new Thickness(14, 12, 14, 12),
                Margin = new Thickness(0, 0, 0, 12)
            };

            var st = new StackPanel();
            var header = new StackPanel { Margin = new Thickness(0, 0, 0, 8) };
            header.Children.Add(new TextBlock
            {
                Text = "CPU & Thermal Oscilloscope (GHz, Beban % & Suhu °C)",
                FontSize = 13,
                FontWeight = FontWeights.SemiBold,
                Foreground = ModernTheme.TextPrimary
            });
            _txtCpuLiveStats = new TextBlock
            {
                Text = "Frekuensi: -- GHz  •  Load: --%  •  Suhu: --°C  •  Daya: --",
                FontSize = 11.5,
                Foreground = ModernTheme.AccentVolt,
                FontWeight = FontWeights.SemiBold,
                Margin = new Thickness(0, 2, 0, 0),
                TextTrimming = TextTrimming.CharacterEllipsis
            };
            ModernTheme.SetTabular(_txtCpuLiveStats);
            header.Children.Add(_txtCpuLiveStats);
            st.Children.Add(header);

            // Task Manager-style top axis labels
            var axisTop = new Grid { Margin = new Thickness(0, 0, 0, 3) };
            axisTop.Children.Add(new TextBlock { Text = "% Utilization", FontSize = 10.5, Foreground = ModernTheme.TextMuted, HorizontalAlignment = HorizontalAlignment.Left });
            axisTop.Children.Add(new TextBlock { Text = "100%", FontSize = 10.5, Foreground = ModernTheme.TextMuted, HorizontalAlignment = HorizontalAlignment.Right });
            st.Children.Add(axisTop);

            // Task Manager-style Chart Container (2D Grid + Cyan-tinted frame)
            var chartBorder = new Border
            {
                Background = ModernTheme.BrushFromHex("#070B10"),
                BorderBrush = ModernTheme.BrushFromHex("#24384A"),
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(4),
                Height = 104,
                ClipToBounds = true
            };

            _cpuChartCanvas = new Canvas { ClipToBounds = true };
            _cpuChartCanvas.SizeChanged += delegate { RedrawCpuChart(); };

            _cpuGhzArea = new Polygon
            {
                Fill = new LinearGradientBrush(
                    Color.FromArgb(68, 56, 189, 248),
                    Color.FromArgb(14, 56, 189, 248),
                    90)
            };
            _cpuLoadLine = new Polyline
            {
                Stroke = ModernTheme.AccentBlue,
                StrokeThickness = 1.8,
                StrokeLineJoin = PenLineJoin.Round
            };
            _cpuGhzLine = new Polyline
            {
                Stroke = ModernTheme.AccentVolt,
                StrokeThickness = 1.6,
                StrokeDashArray = new DoubleCollection { 4, 2 },
                StrokeLineJoin = PenLineJoin.Round
            };
            _cpuTempLine = new Polyline
            {
                Stroke = ModernTheme.AccentAmber,
                StrokeThickness = 1.7,
                StrokeLineJoin = PenLineJoin.Round
            };

            _cpuChartCanvas.Children.Add(_cpuGhzArea);
            _cpuChartCanvas.Children.Add(_cpuLoadLine);
            _cpuChartCanvas.Children.Add(_cpuGhzLine);
            _cpuChartCanvas.Children.Add(_cpuTempLine);
            chartBorder.Child = _cpuChartCanvas;
            st.Children.Add(chartBorder);

            // Task Manager-style bottom axis labels
            var axisBot = new Grid { Margin = new Thickness(0, 3, 0, 0) };
            axisBot.Children.Add(new TextBlock { Text = "60 seconds", FontSize = 10.5, Foreground = ModernTheme.TextMuted, HorizontalAlignment = HorizontalAlignment.Left });
            axisBot.Children.Add(new TextBlock { Text = "0", FontSize = 10.5, Foreground = ModernTheme.TextMuted, HorizontalAlignment = HorizontalAlignment.Right });
            st.Children.Add(axisBot);

            // Legend + Before/After strip (no overlap)
            var footerGrid = new Grid { Margin = new Thickness(0, 6, 0, 0) };
            footerGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            footerGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });

            var legend = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
            legend.Children.Add(CreateLegendDot(ModernTheme.AccentBlue, "Load (%)"));
            legend.Children.Add(CreateLegendDot(ModernTheme.AccentVolt, string.Format("Clock (0–{0:0.0}G)", _hardware.MaxTurboGhz)));
            legend.Children.Add(CreateLegendDot(ModernTheme.AccentAmber, "Suhu (0–100°C)"));
            Grid.SetColumn(legend, 0);
            footerGrid.Children.Add(legend);

            _txtCpuCompareBadge = new TextBlock
            {
                Text = "Pilih preset untuk perbandingan Sebelum -> Sesudah",
                FontSize = 11,
                Foreground = ModernTheme.TextSecondary,
                TextTrimming = TextTrimming.CharacterEllipsis,
                HorizontalAlignment = HorizontalAlignment.Right,
                VerticalAlignment = VerticalAlignment.Center
            };
            ModernTheme.SetTabular(_txtCpuCompareBadge);
            Grid.SetColumn(_txtCpuCompareBadge, 1);
            footerGrid.Children.Add(_txtCpuCompareBadge);

            st.Children.Add(footerGrid);

            card.Child = st;
            return card;
        }

        private StackPanel CreateLegendDot(SolidColorBrush color, string text)
        {
            var st = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 0, 16, 0) };
            st.Children.Add(new Ellipse { Width = 8, Height = 8, Fill = color, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 6, 0) });
            st.Children.Add(new TextBlock { Text = text, FontSize = 11, Foreground = ModernTheme.TextMuted });
            return st;
        }

        private void RedrawCpuChart()
        {
            if (_cpuChartCanvas == null || _cpuChartCanvas.ActualWidth <= 10 || _cpuChartCanvas.ActualHeight <= 10)
                return;

            double w = _cpuChartCanvas.ActualWidth;
            double h = _cpuChartCanvas.ActualHeight;

            // Remove old gridlines (keep 4 series shapes)
            while (_cpuChartCanvas.Children.Count > 4)
                _cpuChartCanvas.Children.RemoveAt(0);

            double maxGhzScale = Math.Max(3.5, _hardware.MaxTurboGhz);
            var gridBrush = ModernTheme.BrushFromHex("#162330");

            // Task Manager-style 2D Grid (Horizontal + Vertical)
            for (int r = 1; r < 5; r++)
            {
                double y = (r / 5.0) * h;
                _cpuChartCanvas.Children.Insert(0, new Line
                {
                    X1 = 0, X2 = w, Y1 = y, Y2 = y,
                    Stroke = gridBrush, StrokeThickness = 0.8
                });
            }
            for (int c = 1; c < 10; c++)
            {
                double x = (c / 10.0) * w;
                _cpuChartCanvas.Children.Insert(0, new Line
                {
                    X1 = x, X2 = x, Y1 = 0, Y2 = h,
                    Stroke = gridBrush, StrokeThickness = 0.8
                });
            }

            int count = _cpuGhzHistory.Count;
            if (count < 2) return;

            var ghzPts = new PointCollection();
            var areaPts = new PointCollection();
            var loadPts = new PointCollection();
            var tempPts = new PointCollection();

            areaPts.Add(new Point(0, h));
            for (int i = 0; i < count; i++)
            {
                double x = (double)i / (MaxCpuSamples - 1) * w;
                double ghzNorm = Math.Max(0, Math.Min(1.0, _cpuGhzHistory[i] / maxGhzScale));
                double loadNorm = Math.Max(0, Math.Min(1.0, _cpuLoadHistory[i] / 100.0));

                double yGhz = h - (ghzNorm * (h - 6)) - 3;
                double yLoad = h - (loadNorm * (h - 6)) - 3;

                ghzPts.Add(new Point(x, yGhz));
                loadPts.Add(new Point(x, yLoad));
                areaPts.Add(new Point(x, yLoad));

                if (i < _cpuTempHistory.Count && _cpuTempHistory[i] > 0)
                {
                    double tempNorm = Math.Max(0, Math.Min(1.0, _cpuTempHistory[i] / 100.0));
                    double yTemp = h - (tempNorm * (h - 6)) - 3;
                    tempPts.Add(new Point(x, yTemp));
                }
            }
            double lastX = (double)(count - 1) / (MaxCpuSamples - 1) * w;
            areaPts.Add(new Point(lastX, h));

            _cpuGhzLine.Points = ghzPts;
            _cpuGhzArea.Points = areaPts;
            _cpuLoadLine.Points = loadPts;
            if (_cpuTempLine != null) _cpuTempLine.Points = tempPts;
        }

        private Border CreateMetricCard(string label, TextBlock valueBlock, TextBlock subBlock, Thickness margin)
        {
            var card = new Border
            {
                Background = ModernTheme.BgCard,
                BorderBrush = ModernTheme.BorderSubtle,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(10),
                Padding = new Thickness(16, 13, 16, 13),
                Margin = margin
            };
            var st = new StackPanel();
            st.Children.Add(new TextBlock
            {
                Text = label,
                FontSize = 12,
                Foreground = ModernTheme.TextSecondary,
                Margin = new Thickness(0, 0, 0, 5)
            });
            st.Children.Add(valueBlock);
            st.Children.Add(subBlock);
            card.Child = st;
            return card;
        }

        private Border CreateModeCard(
            T480sProfile profile, string iconData, string tagText, SolidColorBrush accent,
            string title, string desc, string btnText, double perfRatio, double effRatio, Thickness margin)
        {
            var card = new Border
            {
                Background = ModernTheme.BgCard,
                BorderBrush = ModernTheme.BorderSubtle,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(10),
                Padding = new Thickness(12, 10, 12, 10),
                Margin = margin
            };
            _modeCards[profile] = card;

            var dock = new DockPanel();

            var topRow = new Grid { Margin = new Thickness(0, 0, 0, 5) };
            topRow.Children.Add(UiIcons.CreateIcon(iconData, accent, 18));

            var rightBadges = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right };
            var editPill = new Border
            {
                Background = ModernTheme.BgCardElevated,
                BorderBrush = ModernTheme.BorderHover,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(6),
                Padding = new Thickness(8, 2.5, 8, 2.5),
                Margin = new Thickness(0, 0, 6, 0),
                Cursor = System.Windows.Input.Cursors.Hand
            };
            editPill.Child = new TextBlock { Text = "Edit", FontSize = 10.5, FontWeight = FontWeights.SemiBold, Foreground = ModernTheme.TextSecondary };
            editPill.MouseLeftButtonUp += delegate { OpenPresetEditor(profile, title); };

            var pill = new Border
            {
                Background = ModernTheme.BgInput,
                BorderBrush = ModernTheme.BorderSubtle,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(6),
                Padding = new Thickness(8, 2.5, 8, 2.5)
            };
            var tagBlock = new TextBlock { Text = tagText, FontSize = 10.5, FontWeight = FontWeights.SemiBold, Foreground = accent };
            ModernTheme.SetTabular(tagBlock);
            _modeTagLabels[profile] = tagBlock;
            pill.Child = tagBlock;

            rightBadges.Children.Add(editPill);
            rightBadges.Children.Add(pill);
            topRow.Children.Add(rightBadges);
            DockPanel.SetDock(topRow, Dock.Top);
            dock.Children.Add(topRow);

            var btn = CreateButton(btnText, accent, accent);
            btn.Margin = new Thickness(0, 8, 0, 0);
            btn.Padding = new Thickness(12, 6, 12, 6);
            btn.Click += delegate { ApplyPowerProfileAsync(profile); };
            _modeApplyButtons[profile] = btn;
            DockPanel.SetDock(btn, Dock.Bottom);
            dock.Children.Add(btn);

            var body = new StackPanel();
            body.Children.Add(new TextBlock
            {
                Text = title,
                FontSize = 13.5,
                FontWeight = FontWeights.Bold,
                Foreground = ModernTheme.TextPrimary,
                Margin = new Thickness(0, 0, 0, 2)
            });
            body.Children.Add(new TextBlock
            {
                Text = desc,
                FontSize = 11.2,
                Foreground = ModernTheme.TextSecondary,
                TextWrapping = TextWrapping.Wrap,
                LineHeight = 15,
                Margin = new Thickness(0, 0, 0, 6)
            });

            // Mini Profile Comparison Bars (Clock Boost vs Power Efficiency)
            body.Children.Add(CreateMiniBarRow("Target Clock / Boost", perfRatio, accent));
            body.Children.Add(CreateMiniBarRow("Efisiensi Baterai / Suhu", effRatio, ModernTheme.AccentGreen));

            var measuredTxt = new TextBlock
            {
                Text = "Terukur di sesi ini: belum diuji",
                FontSize = 11,
                Foreground = ModernTheme.TextMuted,
                Margin = new Thickness(0, 5, 0, 0)
            };
            ModernTheme.SetTabular(measuredTxt);
            _modeMeasuredLabels[profile] = measuredTxt;
            body.Children.Add(measuredTxt);

            dock.Children.Add(body);
            card.Child = dock;
            return card;
        }

        private Grid CreateMiniBarRow(string label, double ratio, SolidColorBrush color)
        {
            var g = new Grid { Margin = new Thickness(0, 2, 0, 3) };
            g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(132) });
            g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });

            g.Children.Add(new TextBlock
            {
                Text = label,
                FontSize = 10.5,
                Foreground = ModernTheme.TextMuted,
                VerticalAlignment = VerticalAlignment.Center
            });

            var track = new Grid { Height = 5, VerticalAlignment = VerticalAlignment.Center };
            track.Children.Add(new Border { Background = ModernTheme.BgInput, CornerRadius = new CornerRadius(2.5) });
            var barGrid = new Grid();
            barGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(ratio, GridUnitType.Star) });
            barGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1.0 - ratio, GridUnitType.Star) });
            var fill = new Border { Background = color, CornerRadius = new CornerRadius(2.5) };
            Grid.SetColumn(fill, 0);
            barGrid.Children.Add(fill);
            track.Children.Add(barGrid);

            Grid.SetColumn(track, 1);
            g.Children.Add(track);
            return g;
        }

        // ==================== PAGE 2: MEMORY CLEANER & NOTIFICATIONS ====================
        private UIElement BuildMemoryPage()
        {
            var stack = new StackPanel();
            stack.Children.Add(CreatePageHeader(
                "Pembersih RAM, Otomatisasi & Notifikasi",
                "Mengadopsi mesin WinMemoryCleaner langsung ke aplikasi. Atur pembersihan otomatis beserta notifikasi desktop agar Anda tahu persis kapan RAM dibersihkan di background."));

            var actionBar = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 0, 0, 16) };
            var btnClean = CreateButton("Bersihkan RAM Sekarang", ModernTheme.AccentRed, ModernTheme.AccentRed);
            btnClean.Padding = new Thickness(18, 9, 18, 9);
            btnClean.Click += delegate { RunMemoryCleanAsync("Manual"); };

            var btnSafe = CreateButton("Pilih Rekomendasi Aman", ModernTheme.BgCardElevated, ModernTheme.BorderHover);
            btnSafe.Margin = new Thickness(10, 0, 0, 0);
            btnSafe.Click += delegate
            {
                _chkWorkingSet.IsChecked = true;
                _chkStandby.IsChecked = true;
                _chkStandbyLow.IsChecked = false;
                _chkModifiedPage.IsChecked = true;
                _chkCombinedPage.IsChecked = true;
                _chkSystemCache.IsChecked = true;
                _chkModifiedFile.IsChecked = false;
                _chkRegistryCache.IsChecked = false;
                Log("Memilih area pembersihan RAM yang aman & direkomendasikan.");
            };

            actionBar.Children.Add(btnClean);
            actionBar.Children.Add(btnSafe);
            stack.Children.Add(actionBar);

            var autoCard = CreateGroupCard("Otomatisasi di Background");
            var autoStack = (StackPanel)autoCard.Child;

            _chkAutoClean = CreateToggleRow(autoStack,
                "Aktifkan Pembersihan Otomatis",
                "Berjalan diam-diam di background dan membersihkan RAM otomatis saat pemakaian melewati batas ambang.");

            _chkSafeAutoClean = CreateToggleRow(autoStack,
                "Mode Aman SSD & Anti-Stutter (Disarankan)",
                "Saat Auto-Clean di bawah 85% RAM, hanya bersihkan cache (Standby/Modified/Combined) tanpa memangkas WorkingSet agar SSD awet & bebas stutter.",
                true);

            var rowInt = new Grid { Margin = new Thickness(0, 10, 0, 10) };
            rowInt.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            rowInt.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(90) });
            rowInt.Children.Add(CreateSettingLabel("Jeda Minimal Antar Pembersihan (Menit)", "Mencegah pembersihan terjadi terlalu sering berturut-turut."));
            _txtInterval = new TextBox { Text = "5", HorizontalContentAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
            Grid.SetColumn(_txtInterval, 1);
            rowInt.Children.Add(_txtInterval);
            autoStack.Children.Add(rowInt);

            var rowThr = new Grid { Margin = new Thickness(0, 4, 0, 10) };
            rowThr.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            rowThr.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(90) });
            rowThr.Children.Add(CreateSettingLabel("Ambang Batas RAM (%)", "Otomatis membersihkan RAM ketika penggunaan mencapai persentase ini (disarankan 75%)."));
            _txtThreshold = new TextBox { Text = "75", HorizontalContentAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
            Grid.SetColumn(_txtThreshold, 1);
            rowThr.Children.Add(_txtThreshold);
            autoStack.Children.Add(rowThr);

            autoStack.Children.Add(new TextBlock
            {
                Text = "Daftar Proses yang Dilindungi (tidak ikut dipangkas, pisahkan dengan koma):",
                FontSize = 12,
                Foreground = ModernTheme.TextSecondary,
                Margin = new Thickness(0, 4, 0, 6)
            });
            _txtExclusions = new TextBox { TextWrapping = TextWrapping.Wrap, Height = 52 };
            autoStack.Children.Add(_txtExclusions);

            var notifCard = CreateGroupCard("Sistem Notifikasi Pembersihan RAM");
            var notifStack = (StackPanel)notifCard.Child;

            _chkNotifyAuto = CreateToggleRow(notifStack,
                "Beritahu Saat Auto-Clean Background Berjalan",
                "Menampilkan notifikasi setiap kali pembersihan otomatis dipicu di background agar Anda tahu aplikasi bekerja sesuai jadwal.");

            _chkNotifyManual = CreateToggleRow(notifStack,
                "Beritahu Saat Pembersihan Manual / System Tray",
                "Menampilkan ringkasan jumlah MB RAM yang berhasil dibebaskan setelah pembersihan manual.");

            _chkUseToast = CreateToggleRow(notifStack,
                "Popup Toast Modern ATunnerCode (Pojok Kanan Bawah)",
                "Notifikasi gelap dengan logo ATunnerCode yang tetap tampil jelas meskipun Focus Assist Windows aktif.");

            _chkUseTrayBalloon = CreateToggleRow(notifStack,
                "Notifikasi Bawaan Windows (System Tray Balloon)",
                "Mengirim pemberitahuan ke Action Center / System Tray Windows.",
                true);

            _txtLastCleanSummary = new TextBlock
            {
                Text = "Status: Belum ada pembersihan pada sesi ini.",
                FontSize = 12,
                Foreground = ModernTheme.AccentAmber,
                Margin = new Thickness(0, 10, 0, 12)
            };
            notifStack.Children.Add(_txtLastCleanSummary);

            var notifBtns = new StackPanel { Orientation = Orientation.Horizontal };
            var btnSaveAllRam = CreateButton("Simpan Pengaturan Auto-Clean & Notifikasi", ModernTheme.AccentBlue, ModernTheme.AccentBlue);
            btnSaveAllRam.Click += delegate { SaveUiToSettings(); Log("Pengaturan Auto-Clean & Notifikasi berhasil disimpan."); };

            var btnTestNotif = CreateButton("Tes Notifikasi Sekarang", ModernTheme.BgCardElevated, ModernTheme.BorderHover);
            btnTestNotif.Margin = new Thickness(10, 0, 0, 0);
            btnTestNotif.Click += delegate
            {
                SaveUiToSettings();
                ShowCleanNotification("Tes Notifikasi", 384.5, 76, 58, 120);
                Log("Notifikasi tes dikirim sesuai pengaturan Anda.");
            };
            notifBtns.Children.Add(btnSaveAllRam);
            notifBtns.Children.Add(btnTestNotif);
            notifStack.Children.Add(notifBtns);

            stack.Children.Add(autoCard);
            stack.Children.Add(notifCard);

            var areaCard = CreateGroupCard("Area Memori yang Dibersihkan");
            var areaStack = (StackPanel)areaCard.Child;
            _chkWorkingSet = CreateToggleRow(areaStack, "Working Set (Memori Aplikasi)", "Memangkas RAM berlebih dari aplikasi yang sedang terbuka agar memori tersedia lebih lega.");
            _chkStandby = CreateToggleRow(areaStack, "Standby List — Paling Efektif", "Menghapus cache file lama di RAM tanpa menutup aplikasi yang sedang berjalan.");
            _chkStandbyLow = CreateToggleRow(areaStack, "Standby List (Prioritas Rendah)", "Versi lebih ringan yang hanya membersihkan cache prioritas rendah.");
            _chkModifiedPage = CreateToggleRow(areaStack, "Modified Page List", "Menyimpan data tertunda ke SSD lalu membebaskan halamannya dari RAM.");
            _chkCombinedPage = CreateToggleRow(areaStack, "Combined Page List", "Menggabungkan halaman memori identik di RAM untuk menghemat kapasitas.");
            _chkSystemCache = CreateToggleRow(areaStack, "System File Cache", "Membersihkan cache sistem file Windows yang membesar saat menyalin file.");
            _chkModifiedFile = CreateToggleRow(areaStack, "Modified File Cache (Flush Drive)", "Menulis buffer disk yang tertunda langsung ke SSD.");
            _chkRegistryCache = CreateToggleRow(areaStack, "Registry Cache", "Merapikan cache registry Windows di memori.", true);

            stack.Children.Add(areaCard);
            return stack;
        }

        // ==================== PAGE 3: CPU & UHD 620 ====================
        private UIElement BuildCpuGpuPage()
        {
            var stack = new StackPanel();
            string cpuTitle = _hardware.IsIntelCpu
                ? string.Format("Tuning CPU & {0}", _hardware.GpuSummary.Replace("Intel(R) ", ""))
                : string.Format("Tuning CPU ({0}) & iGPU", _hardware.PlatformClass);
            stack.Children.Add(CreatePageHeader(
                cpuTitle,
                string.Format("Atur agresivitas Turbo Boost (Max {0:0.0} GHz), frekuensi min/max, EPP, manajemen daya iGPU, dan stabilitas kecerahan layar.", _hardware.MaxTurboGhz)));

            var card = CreateGroupCard("Pengaturan Halus (Tier-1 Universal • Saat Colok Charger / AC)");
            var st = (StackPanel)card.Child;

            var rowBoost = CreateControlRow(st,
                "Mode Turbo Boost CPU",
                string.Format("Menentukan agresivitas clock hingga {0:0.0} GHz. Pilih 'Aggressive' jika menggunakan cooler optimal untuk performa penuh.", _hardware.MaxTurboGhz));
            _cmbBoostMode = new ComboBox { Width = 250 };
            _cmbBoostMode.Items.Add("0 - Disabled (Paling Adem)");
            _cmbBoostMode.Items.Add("1 - Enabled (Standar)");
            _cmbBoostMode.Items.Add("2 - Aggressive (Overclock Boost)");
            _cmbBoostMode.Items.Add("3 - Efficient Enabled (Rekomendasi)");
            _cmbBoostMode.Items.Add("4 - Efficient Aggressive");
            _cmbBoostMode.SelectedIndex = 3;
            Grid.SetColumn(_cmbBoostMode, 1);
            rowBoost.Children.Add(_cmbBoostMode);

            var rowEpp = new Grid { Margin = new Thickness(0, 10, 0, 12) };
            rowEpp.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            rowEpp.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(250) });
            rowEpp.Children.Add(CreateSettingLabel("SpeedShift EPP (0 = Ngebut, 100 = Hemat)", "Mengatur seberapa cepat CPU merespons beban kerja. 0 = clock maksimal instan."));
            var eppPanel = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
            _sldEpp = new Slider { Width = 195, Minimum = 0, Maximum = 100, Value = 35, IsSnapToTickEnabled = true, TickFrequency = 5, VerticalAlignment = VerticalAlignment.Center };
            _txtEppBadge = new TextBlock { Text = "35", Width = 42, TextAlignment = TextAlignment.Right, FontWeight = FontWeights.Bold, Foreground = ModernTheme.AccentBlue, VerticalAlignment = VerticalAlignment.Center };
            _sldEpp.ValueChanged += delegate { _txtEppBadge.Text = ((int)_sldEpp.Value).ToString(); };
            eppPanel.Children.Add(_sldEpp);
            eppPanel.Children.Add(_txtEppBadge);
            Grid.SetColumn(eppPanel, 1);
            rowEpp.Children.Add(eppPanel);
            st.Children.Add(rowEpp);
            st.Children.Add(CreateDivider());

            var rowMin = CreateControlRow(st,
                "Batas Minimal CPU (%)",
                "Set ke 100% saat mode Overclock agar clock CPU selalu siaga di frekuensi tinggi (default: 5%).");
            _txtMinCpu = new TextBox { Text = "5", Width = 90, HorizontalContentAlignment = HorizontalAlignment.Center };
            Grid.SetColumn(_txtMinCpu, 1);
            rowMin.Children.Add(_txtMinCpu);

            var rowMax = CreateControlRow(st,
                "Batas Maksimal CPU (%)",
                "100% membuka penuh Turbo Boost hingga 4.2 GHz; turunkan ke 85–95% jika ingin menjaga suhu tetap rendah.");
            _txtMaxCpu = new TextBox { Text = "100", Width = 90, HorizontalContentAlignment = HorizontalAlignment.Center };
            Grid.SetColumn(_txtMaxCpu, 1);
            rowMax.Children.Add(_txtMaxCpu);

            var rowUhd = CreateControlRow(st,
                "Intel UHD 620 Power Plan",
                "Mengatur prioritas daya GPU terintegrasi untuk rendering UI, video HD, dan game ringan.");
            _cmbUhdMode = new ComboBox { Width = 250 };
            _cmbUhdMode.Items.Add("0 - Maximum Battery Life");
            _cmbUhdMode.Items.Add("1 - Balanced (Seimbang)");
            _cmbUhdMode.Items.Add("2 - Maximum Performance");
            _cmbUhdMode.SelectedIndex = 1;
            Grid.SetColumn(_cmbUhdMode, 1);
            rowUhd.Children.Add(_cmbUhdMode);

            _chkActiveCooling = CreateToggleRow(st,
                "Pendinginan Aktif (Kipas Prioritas)",
                "Kipas akan berputar maksimal lebih dulu sebelum CPU menurunkan kecepatan (thermal throttling).");
            _chkActiveCooling.IsChecked = true;

            bool? dpst = PowerTuner.GetIntelDpstEnabled();
            _txtDpstState = new TextBlock
            {
                Text = dpst.HasValue ? (dpst.Value ? "Status saat ini: Aktif" : "Status saat ini: Nonaktif (Disarankan)") : "Status: Tidak terdeteksi",
                FontSize = 11.5,
                Foreground = ModernTheme.AccentAmber,
                Margin = new Thickness(0, 2, 0, 8)
            };
            _chkDpst = CreateToggleRow(st,
                "Intel DPST (Auto-Contrast Layar)",
                "DPST sering membuat layar T480s berubah terang/redup sendiri. Matikan agar warna & kecerahan layar stabil (butuh restart).",
                true);
            _chkDpst.IsChecked = dpst ?? true;
            _chkDpst.Click += delegate
            {
                bool want = _chkDpst.IsChecked == true;
                Log(PowerTuner.SetIntelDpst(want));
                bool? now = PowerTuner.GetIntelDpstEnabled();
                _txtDpstState.Text = now.HasValue ? (now.Value ? "Status saat ini: Aktif" : "Status saat ini: Nonaktif (Disarankan)") : "Status: Tidak terdeteksi";
            };
            st.Children.Add(_txtDpstState);

            var btnApply = CreateButton("Terapkan Pengaturan CPU & UHD 620", ModernTheme.AccentBlue, ModernTheme.AccentBlue);
            btnApply.HorizontalAlignment = HorizontalAlignment.Left;
            btnApply.Margin = new Thickness(0, 8, 0, 0);
            btnApply.Click += delegate
            {
                int boostIdx = _cmbBoostMode.SelectedIndex;
                int epp = (int)_sldEpp.Value;
                int minCpu = Math.Max(5, Math.Min(100, ParseInt(_txtMinCpu.Text, 5)));
                int maxCpu = Math.Max(minCpu, Math.Min(100, ParseInt(_txtMaxCpu.Text, 100)));
                int uhdIdx = _cmbUhdMode.SelectedIndex;
                bool activeCool = _chkActiveCooling.IsChecked == true;
                _txtMinCpu.Text = minCpu.ToString();
                _txtMaxCpu.Text = maxCpu.ToString();

                _beforeCompareText = string.Format("{0} ({1:0.00} GHz)", _currentModeName, _latestCpuGhz);

                RunBackgroundTask("Menerapkan pengaturan CPU & UHD 620...", ModernTheme.AccentBlue, delegate(Action<int, string> report)
                {
                    report(35, "Mengatur Turbo Boost & SpeedShift EPP...");
                    Thread.Sleep(180);
                    report(75, "Menerapkan daya Intel UHD 620 & Cooling Policy...");
                    string msg = _powerTuner.ApplyCustom(boostIdx, epp, minCpu, maxCpu, uhdIdx, activeCool);
                    Dispatcher.BeginInvoke(new Action(delegate { Log(msg); }));
                    return "Pengaturan CPU & UHD 620 berhasil diterapkan!";
                }, delegate
                {
                    RefreshLivePowerStateAsync();
                });
            };
            st.Children.Add(btnApply);

            stack.Children.Add(card);
            return stack;
        }

        // ==================== PAGE 4: THROTTLESTOP & OVERCLOCK ====================
        private UIElement BuildThrottleStopPage()
        {
            var stack = new StackPanel();
            stack.Children.Add(CreatePageHeader(
                "Power Limit PL1/PL2 & Boost (ThrottleStop Opsional — Intel Tier-2)",
                string.Format("Buka batas daya standar {0}W ({1}) menjadi lebih tinggi sesuai kapasitas pendingin. Untuk laptop non-Intel, gunakan Mode Performa Tier-1 di Dashboard.",
                    _hardware.BaselineTdpWatts, _hardware.PlatformClass)));

            var notice = new Border
            {
                Background = ModernTheme.BrushFromHex(_hardware.IsIntelCpu ? "#182230" : "#2B1E14"),
                BorderBrush = ModernTheme.BrushFromHex(_hardware.IsIntelCpu ? "#2A4260" : "#854D0E"),
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(8),
                Padding = new Thickness(14, 10, 14, 10),
                Margin = new Thickness(0, 0, 0, 16)
            };
            notice.Child = new TextBlock
            {
                Text = _hardware.IsIntelCpu
                    ? string.Format("Info Teknis ({0}): Multiplier maksimum hardware {1}x ({2:0.0} GHz). Mode Overclock di sini membuka batas daya PL1/PL2 + Sync MMIO + mengunci SpeedShift Multiplier. Jika ThrottleStop tidak dipakai, Tier-1 Windows Power & EPP di Dashboard tetap bekerja mandiri.",
                        _hardware.PlatformClass, _hardware.MaxTurboMultiplier, _hardware.MaxTurboGhz)
                    : "Prosesor non-Intel (AMD Ryzen) terdeteksi. ThrottleStop hanya berlaku untuk CPU Intel — gunakan 4 Mode Performa Tier-1 (Windows Power & EPP) di Dashboard yang sudah aktif otomatis tanpa ThrottleStop.",
                FontSize = 12,
                Foreground = ModernTheme.BrushFromHex(_hardware.IsIntelCpu ? "#93C5FD" : "#FCD34D"),
                TextWrapping = TextWrapping.Wrap,
                LineHeight = 17.5
            };
            stack.Children.Add(notice);

            var card = CreateGroupCard("Konfigurasi ThrottleStop 9.6 (Format MSR 0x610 & SpeedShift)");
            var st = (StackPanel)card.Child;

            st.Children.Add(new TextBlock { Text = "Lokasi File ThrottleStop.exe", FontSize = 12.5, FontWeight = FontWeights.SemiBold, Foreground = ModernTheme.TextPrimary, Margin = new Thickness(0, 0, 0, 6) });
            var pathGrid = new Grid { Margin = new Thickness(0, 0, 0, 16) };
            pathGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            pathGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            _txtTsPath = new TextBox { Text = _throttleStop.ExecutablePath };
            Grid.SetColumn(_txtTsPath, 0);
            var btnBrowse = CreateButton("Cari File...", ModernTheme.BgCardElevated, ModernTheme.BorderHover);
            btnBrowse.Margin = new Thickness(10, 0, 0, 0);
            btnBrowse.Click += delegate
            {
                var dlg = new OpenFileDialog { Filter = "ThrottleStop|ThrottleStop.exe|Executable|*.exe" };
                if (dlg.ShowDialog() == true)
                {
                    _txtTsPath.Text = dlg.FileName;
                    _throttleStop.ExecutablePath = dlg.FileName;
                    _settings.ThrottleStopPath = dlg.FileName;
                    _settings.Save();
                }
            };
            Grid.SetColumn(btnBrowse, 1);
            pathGrid.Children.Add(_txtTsPath);
            pathGrid.Children.Add(btnBrowse);
            st.Children.Add(pathGrid);

            st.Children.Add(new TextBlock { Text = "Preset Cepat ThinkPad T480s:", FontSize = 12.5, FontWeight = FontWeights.SemiBold, Foreground = ModernTheme.TextPrimary, Margin = new Thickness(0, 0, 0, 8) });
            var presets = new WrapPanel { Margin = new Thickness(0, 0, 0, 14) };

            var p1 = CreateButton("Quiet Spot 15W/25W (EPP 168)", ModernTheme.BrushFromHex("#193829"), ModernTheme.BrushFromHex("#22543D"));
            p1.Margin = new Thickness(0, 0, 8, 8);
            p1.Click += delegate { SetTsInputs(15, 25, 1, 42, 168, true, false); };

            var p2 = CreateButton("Sweet Spot 25W/44W (EPP 90)", ModernTheme.BrushFromHex("#142D46"), ModernTheme.BrushFromHex("#1E4E79"));
            p2.Margin = new Thickness(0, 0, 8, 8);
            p2.Click += delegate { SetTsInputs(25, 44, 1, 42, 90, true, false); };

            var p3 = CreateButton("Performa 35W/44W (EPP 0)", ModernTheme.BrushFromHex("#3B2B14"), ModernTheme.BrushFromHex("#6B4E1E"));
            p3.Margin = new Thickness(0, 0, 8, 8);
            p3.Click += delegate { SetTsInputs(35, 44, 12, 42, 0, true, false); };

            var p4 = CreateButton("Overclock Cooler 44W/51W (30–42x, EPP 0)", ModernTheme.BrushFromHex("#3B191B"), ModernTheme.BrushFromHex("#7F1D1D"));
            p4.Margin = new Thickness(0, 0, 0, 8);
            p4.Click += delegate { SetTsInputs(44, 51, 30, 42, 0, true, false); };

            presets.Children.Add(p1);
            presets.Children.Add(p2);
            presets.Children.Add(p3);
            presets.Children.Add(p4);
            st.Children.Add(presets);

            var valGrid = new UniformGrid { Columns = 2, Margin = new Thickness(0, 0, 0, 12) };
            _txtPl1 = AddLabeledInput(valGrid, "Long Power PL1 Sustained (10–60 Watt)", "25", new Thickness(0, 0, 10, 10));
            _txtPl2 = AddLabeledInput(valGrid, "Short Power PL2 Boost (15–70 Watt)", "44", new Thickness(10, 0, 0, 10));
            _txtSstMin = AddLabeledInput(valGrid, "SpeedShift Min Multiplier (1–42x, mis. 30 = 3.0 GHz)", "1", new Thickness(0, 0, 10, 10));
            _txtSstMax = AddLabeledInput(valGrid, "SpeedShift Max Multiplier (1–42x, 42 = 4.2 GHz)", "42", new Thickness(10, 0, 0, 10));
            _txtTsEpp = AddLabeledInput(valGrid, "SpeedShift EPP Hardware (0=OC, 90=Harian, 168=Quiet)", "90", new Thickness(0, 0, 10, 0));
            st.Children.Add(valGrid);

            _chkSyncMmio = CreateToggleRow(st,
                "Sync MMIO (Wajib di ThinkPad T480s)",
                "Menyamakan batas MMIO (yang defaultnya terkunci di 13W) agar mengikuti nilai PL1/PL2 baru.");
            _chkSyncMmio.IsChecked = true;

            _chkClampPl = CreateToggleRow(st,
                "Clamp Power Limit (Matikan untuk Performa Maksimal)",
                "Jika aktif, CPU boleh diturunkan di bawah base clock saat menyentuh PL1/PL2. Disarankan OFF.");
            _chkClampPl.IsChecked = false;

            _chkAutoApplyStartup = CreateToggleRow(st,
                "Cek & Terapkan Preset Otomatis Saat Aplikasi Dibuka",
                "Saat startup, otomatis cek ThrottleStop.exe (atau download jika belum ada), lalu terapkan preset terakhir beserta ThrottleStop.",
                true);
            _chkAutoApplyStartup.IsChecked = true;

            var actRow = new WrapPanel { Margin = new Thickness(0, 12, 0, 0) };
            var btnApplyRestart = CreateButton("Terapkan & Restart ThrottleStop", ModernTheme.AccentRed, ModernTheme.AccentRed);
            btnApplyRestart.Margin = new Thickness(0, 0, 10, 8);
            btnApplyRestart.Click += delegate
            {
                string tsPath = _txtTsPath.Text.Trim();
                int pl1 = ParseInt(_txtPl1.Text, 25);
                int pl2 = ParseInt(_txtPl2.Text, 44);
                int sstMin = ParseInt(_txtSstMin.Text, 1);
                int sstMax = ParseInt(_txtSstMax.Text, 42);
                int epp = ParseInt(_txtTsEpp.Text, 90);
                bool syncMmio = _chkSyncMmio.IsChecked == true;
                bool clamp = _chkClampPl.IsChecked == true;

                _settings.LastPl1Watts = pl1;
                _settings.LastPl2Watts = pl2;
                _settings.LastSstMin = sstMin;
                _settings.LastSstMax = sstMax;
                _settings.LastTsEpp = epp;
                _settings.LastSyncMmio = syncMmio;
                _settings.LastClampPl = clamp;
                _settings.AutoApplyThrottleStopOnStartup = _chkAutoApplyStartup.IsChecked == true;
                _settings.Save();

                RunBackgroundTask("Menerapkan ThrottleStop PL1/PL2 & Overclock...", ModernTheme.AccentRed, delegate(Action<int, string> report)
                {
                    _throttleStop.ExecutablePath = tsPath;
                    report(35, "Menulis format hex MSR 0x610 ke ThrottleStop.ini...");
                    string m1 = _throttleStop.WriteT480sConfig(pl1, pl2, sstMin, sstMax, epp, syncMmio, clamp);
                    Thread.Sleep(220);
                    report(75, "Memulai ulang ThrottleStop untuk mengaktifkan limit daya...");
                    string m2 = _throttleStop.LaunchOrRestart();
                    Dispatcher.BeginInvoke(new Action(delegate { Log(m1); Log(m2); }));
                    return string.Format("ThrottleStop aktif: PL1={0}W, PL2={1}W, Mult={2}-{3}x!", pl1, pl2, sstMin, sstMax);
                });
            };

            var btnSaveOnly = CreateButton("Simpan ke ThrottleStop.ini Saja", ModernTheme.BgCardElevated, ModernTheme.BorderHover);
            btnSaveOnly.Margin = new Thickness(0, 0, 10, 8);
            btnSaveOnly.Click += delegate
            {
                _throttleStop.ExecutablePath = _txtTsPath.Text.Trim();
                Log(_throttleStop.WriteT480sConfig(
                    ParseInt(_txtPl1.Text, 25),
                    ParseInt(_txtPl2.Text, 44),
                    ParseInt(_txtSstMin.Text, 1),
                    ParseInt(_txtSstMax.Text, 42),
                    ParseInt(_txtTsEpp.Text, 90),
                    _chkSyncMmio.IsChecked == true,
                    _chkClampPl.IsChecked == true));
            };

            var btnDownloadTs = CreateButton("Download / Cek ThrottleStop", ModernTheme.AccentBlue, ModernTheme.AccentBlue);
            btnDownloadTs.Margin = new Thickness(0, 0, 10, 8);
            btnDownloadTs.Click += delegate { DownloadThrottleStopAsync(false); };

            var btnCalibrate = CreateButton("Kalibrasi Pendingin (15 Detik)", ModernTheme.BrushFromHex("#193829"), ModernTheme.BrushFromHex("#22543D"));
            btnCalibrate.Margin = new Thickness(0, 0, 0, 8);
            btnCalibrate.Click += delegate { RunThermalCalibrationAsync(); };

            actRow.Children.Add(btnApplyRestart);
            actRow.Children.Add(btnSaveOnly);
            actRow.Children.Add(btnDownloadTs);
            actRow.Children.Add(btnCalibrate);
            st.Children.Add(actRow);

            stack.Children.Add(card);
            return stack;
        }

        private void SetTsInputs(int pl1, int pl2, int sstMin, int sstMax, int epp, bool syncMmio, bool clamp)
        {
            _txtPl1.Text = pl1.ToString();
            _txtPl2.Text = pl2.ToString();
            _txtSstMin.Text = sstMin.ToString();
            _txtSstMax.Text = sstMax.ToString();
            _txtTsEpp.Text = epp.ToString();
            _chkSyncMmio.IsChecked = syncMmio;
            _chkClampPl.IsChecked = clamp;
        }

        private TextBox AddLabeledInput(UniformGrid grid, string label, string defVal, Thickness margin)
        {
            var st = new StackPanel { Margin = margin };
            st.Children.Add(new TextBlock { Text = label, FontSize = 12, Foreground = ModernTheme.TextSecondary, Margin = new Thickness(0, 0, 0, 5) });
            var tb = new TextBox { Text = defVal };
            st.Children.Add(tb);
            grid.Children.Add(st);
            return tb;
        }

        // ==================== PAGE 5: SYSTEM TWEAKS ====================
        private UIElement BuildTweaksPage()
        {
            var stack = new StackPanel();
            stack.Children.Add(CreatePageHeader(
                "Optimasi Sistem, Service Background & Jaringan",
                "Kurangi beban proses Windows yang tidak diperlukan dan optimalkan respons jaringan agar laptop terasa lebih ringan."));

            var card = CreateGroupCard("Daftar Optimasi (Semua Dapat Dikembalikan ke Default)");
            var st = (StackPanel)card.Child;

            _chkTelemetry = CreateToggleRow(st,
                "Matikan Telemetry Windows (DiagTrack)",
                "Menghentikan pengiriman data diagnostik di background agar CPU dan aktivitas disk lebih ringan.");
            _chkTelemetry.IsChecked = true;

            _chkSysMain = CreateToggleRow(st,
                "Matikan SysMain (Superfetch)",
                "Mengurangi aktivitas baca/tulis SSD dan penggunaan RAM otomatis oleh Windows di background.");

            _chkPowerThrottling = CreateToggleRow(st,
                "Matikan Windows Power Throttling",
                "Mencegah Windows membatasi performa aplikasi latar belakang saat meeting, streaming audio, atau gaming.");
            _chkPowerThrottling.IsChecked = true;

            _chkTcpNagle = CreateToggleRow(st,
                "Optimasi Latensi Jaringan (Disable TCP Nagle)",
                "Mengirim paket jaringan tanpa jeda antrean (TCPNoDelay & TcpAckFrequency) untuk menurunkan ping dan mempercepat respons browsing.");
            _chkTcpNagle.IsChecked = true;

            _chkGameMode = CreateToggleRow(st,
                "Aktifkan Windows Game Mode",
                "Memprioritaskan alokasi resource CPU dan Intel UHD 620 untuk aplikasi/game yang sedang dibuka.",
                true);
            _chkGameMode.IsChecked = true;

            _chkAutoStartWindows = CreateToggleRow(st,
                "Auto-Run on Startup (Jalankan Saat Windows Menyala)",
                "Mendaftarkan ATunnerCode ke Windows Task Scheduler (/RL HIGHEST) agar otomatis berjalan saat login tanpa terblokir UAC.",
                true);
            _chkAutoStartWindows.IsChecked = SystemTweaks.IsAutoStartEnabled();
            _chkAutoStartWindows.Click += delegate
            {
                bool want = _chkAutoStartWindows.IsChecked == true;
                string msg = SystemTweaks.SetAutoStart(want);
                Log(msg);
            };

            var btnRow = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 14, 0, 0) };
            var btnApply = CreateButton("Terapkan Optimasi Terpilih", ModernTheme.AccentRed, ModernTheme.AccentRed);
            btnApply.Click += delegate
            {
                bool tel = _chkTelemetry.IsChecked == true;
                bool sysMain = _chkSysMain.IsChecked == true;
                bool pwrThr = _chkPowerThrottling.IsChecked == true;
                bool tcp = _chkTcpNagle.IsChecked == true;
                bool game = _chkGameMode.IsChecked == true;

                RunBackgroundTask("Menerapkan optimasi sistem & jaringan...", ModernTheme.AccentRed, delegate(Action<int, string> report)
                {
                    report(35, "Mengatur service background & Power Throttling...");
                    Thread.Sleep(160);
                    report(75, "Mengoptimalkan registry TCP/IP & Game Mode...");
                    var logs = SystemTweaks.ApplyPerformanceTweaks(tel, sysMain, pwrThr, tcp, game);
                    Dispatcher.BeginInvoke(new Action(delegate { foreach (var line in logs) Log(line); }));
                    return "Optimasi sistem & jaringan berhasil diterapkan!";
                });
            };
            var btnRestore = CreateButton("Kembalikan ke Default Windows", ModernTheme.BgCardElevated, ModernTheme.BorderHover);
            btnRestore.Margin = new Thickness(10, 0, 0, 0);
            btnRestore.Click += delegate
            {
                RunBackgroundTask("Mengembalikan pengaturan default Windows...", ModernTheme.AccentBlue, delegate(Action<int, string> report)
                {
                    report(50, "Memulihkan service & registry jaringan...");
                    var logs = SystemTweaks.RestoreDefaults();
                    Dispatcher.BeginInvoke(new Action(delegate { foreach (var line in logs) Log(line); }));
                    return "Pengaturan default Windows dipulihkan!";
                });
            };
            btnRow.Children.Add(btnApply);
            btnRow.Children.Add(btnRestore);
            st.Children.Add(btnRow);

            stack.Children.Add(card);
            return stack;
        }

        // ==================== PAGE 6: HEALTH & TRANSPARENCY ====================
        private UIElement BuildHealthPage()
        {
            var stack = new StackPanel();
            stack.Children.Add(CreatePageHeader(
                "Kesehatan Perangkat Keras & Transparansi Sistem",
                "Pemantauan berbasis kondisi nyata (Baterai, SSD, Throttling Event ID 37, & Kebersihan OS) tanpa memasang driver kernel Ring-0 pihak ketiga."));

            // Top Hero Diagnostics Strip
            var scoreCard = new Border
            {
                Background = ModernTheme.BgCard,
                BorderBrush = ModernTheme.BorderSubtle,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(10),
                Padding = new Thickness(16),
                Margin = new Thickness(0, 0, 0, 12)
            };
            var sg = new Grid();
            sg.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(116) });
            sg.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            sg.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var scoreBox = new Border
            {
                Background = ModernTheme.BgInput,
                BorderBrush = ModernTheme.BorderSubtle,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(8),
                Padding = new Thickness(10, 10, 10, 10),
                VerticalAlignment = VerticalAlignment.Center
            };
            var scoreInner = new StackPanel { HorizontalAlignment = HorizontalAlignment.Center };
            _txtHealthScore = new TextBlock
            {
                Text = "--/100",
                FontSize = 23,
                FontWeight = FontWeights.Bold,
                Foreground = ModernTheme.AccentGreen,
                HorizontalAlignment = HorizontalAlignment.Center
            };
            ModernTheme.SetTabular(_txtHealthScore);
            scoreInner.Children.Add(_txtHealthScore);
            scoreInner.Children.Add(new TextBlock
            {
                Text = "HEALTH SCORE",
                FontSize = 9.5,
                FontWeight = FontWeights.SemiBold,
                Foreground = ModernTheme.TextMuted,
                HorizontalAlignment = HorizontalAlignment.Center,
                Margin = new Thickness(0, 2, 0, 0)
            });
            scoreBox.Child = scoreInner;
            Grid.SetColumn(scoreBox, 0);

            var advStack = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(14, 0, 16, 0) };
            advStack.Children.Add(new TextBlock { Text = "Ringkasan Diagnostik & Saran Perawatan", FontSize = 14, FontWeight = FontWeights.SemiBold, Foreground = ModernTheme.TextPrimary });
            _txtHealthAdvice = new TextBlock { Text = "Memindai kesehatan sistem...", FontSize = 11.8, Foreground = ModernTheme.TextSecondary, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(0, 4, 0, 8), LineHeight = 16.5 };
            advStack.Children.Add(_txtHealthAdvice);

            var hwBadges = new WrapPanel();
            hwBadges.Children.Add(CreateHwChip(string.Format("Platform: {0}", _hardware.PlatformClass)));
            hwBadges.Children.Add(CreateHwChip(string.Format("CPU: {0}C/{1}T • Max {2:0.0} GHz", _hardware.PhysicalCores, _hardware.LogicalProcessors, _hardware.MaxTurboGhz)));
            hwBadges.Children.Add(CreateHwChip(string.Format("Baseline TDP: {0}W • OS 64-bit", _hardware.BaselineTdpWatts)));
            advStack.Children.Add(hwBadges);
            Grid.SetColumn(advStack, 1);

            var btnScan = CreateButton("Pindai Ulang", ModernTheme.AccentVolt, ModernTheme.AccentVolt);
            btnScan.VerticalAlignment = VerticalAlignment.Center;
            btnScan.Click += delegate { RefreshHealthReportAsync(true); };
            Grid.SetColumn(btnScan, 2);

            sg.Children.Add(scoreBox);
            sg.Children.Add(advStack);
            sg.Children.Add(btnScan);
            scoreCard.Child = sg;
            stack.Children.Add(scoreCard);

            // 3-Column Pitwall Diagnostics Grid
            var grid = new UniformGrid { Columns = 3, Margin = new Thickness(0, 0, 0, 12) };

            _txtBattHealth = new TextBlock { Text = "Memuat...", FontSize = 11.8, Foreground = ModernTheme.TextSecondary, TextWrapping = TextWrapping.Wrap, LineHeight = 18 };
            ModernTheme.SetTabular(_txtBattHealth);
            grid.Children.Add(CreateHealthCard("Baterai & Daya", UiIcons.Battery, ModernTheme.AccentGreen, _txtBattHealth, new Thickness(0, 0, 6, 0)));

            var storageCard = CreateHealthCard("Storage & Kebersihan OS", UiIcons.Memory, ModernTheme.AccentBlue, _txtSsdHealth = new TextBlock { Text = "Memuat...", FontSize = 11.8, Foreground = ModernTheme.TextSecondary, TextWrapping = TextWrapping.Wrap, LineHeight = 18 }, new Thickness(3, 0, 3, 0));
            ModernTheme.SetTabular(_txtSsdHealth);
            _txtOsHealth = new TextBlock { Text = "Memuat...", FontSize = 11.8, Foreground = ModernTheme.TextSecondary, TextWrapping = TextWrapping.Wrap, LineHeight = 18, Margin = new Thickness(0, 6, 0, 0) };
            ModernTheme.SetTabular(_txtOsHealth);
            ((StackPanel)storageCard.Child).Children.Add(_txtOsHealth);
            var btnCleanTemp = CreateButton("Bersihkan Sampah Temp", ModernTheme.AccentRed, ModernTheme.AccentRed);
            btnCleanTemp.HorizontalAlignment = HorizontalAlignment.Left;
            btnCleanTemp.Padding = new Thickness(12, 6, 12, 6);
            btnCleanTemp.FontSize = 11.5;
            btnCleanTemp.Margin = new Thickness(0, 10, 0, 0);
            btnCleanTemp.Click += delegate
            {
                RunBackgroundTask("Membersihkan folder %TEMP% & Windows\\Temp...", ModernTheme.AccentRed, delegate(Action<int, string> report)
                {
                    report(45, "Menghapus file sementara yang tidak terkunci...");
                    double freed = HardwareHealthEngine.CleanTempFolders();
                    Dispatcher.BeginInvoke(new Action(delegate
                    {
                        Log(string.Format("Pembersihan folder Temp selesai: {0:0.0} MB dibebaskan.", freed));
                        RefreshHealthReportAsync(false);
                    }));
                    return string.Format("Sampah Temp dibersihkan: {0:0.0} MB!", freed);
                });
            };
            ((StackPanel)storageCard.Child).Children.Add(btnCleanTemp);
            grid.Children.Add(storageCard);

            _txtThermalHealth = new TextBlock { Text = "Memuat...", FontSize = 11.8, Foreground = ModernTheme.TextSecondary, TextWrapping = TextWrapping.Wrap, LineHeight = 18 };
            ModernTheme.SetTabular(_txtThermalHealth);
            var thermalCard = CreateHealthCard("Termal, CPU & Throttling", UiIcons.Cpu, ModernTheme.AccentAmber, _txtThermalHealth, new Thickness(6, 0, 0, 0));
            _txtThermalStatusBadge = new TextBlock
            {
                Text = "MEMERIKSA...",
                FontSize = 10.5,
                FontWeight = FontWeights.Bold,
                Foreground = ModernTheme.AccentGreen,
                TextWrapping = TextWrapping.Wrap
            };
            _thermalStatusPill = new Border
            {
                Background = ModernTheme.BgInput,
                BorderBrush = ModernTheme.AccentGreen,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(6),
                Padding = new Thickness(9, 5, 9, 5),
                Margin = new Thickness(0, 8, 0, 0),
                Child = _txtThermalStatusBadge
            };
            ((StackPanel)thermalCard.Child).Children.Add(_thermalStatusPill);
            grid.Children.Add(thermalCard);

            stack.Children.Add(grid);

            // Battery Charge Threshold Card (only visible when hardware/driver supported)
            _battThreshCard = CreateGroupCard("Battery Charge Threshold (ThinkPad / OEM)");
            _battThreshCard.Visibility = Visibility.Collapsed;
            var btPanel = (StackPanel)_battThreshCard.Child;
            _txtBattThresholdInfo = new TextBlock
            {
                Text = "Mendeteksi dukungan kontrol batas cas ThinkPad/OEM...",
                FontSize = 11.8,
                Foreground = ModernTheme.TextSecondary,
                TextWrapping = TextWrapping.Wrap,
                Margin = new Thickness(0, 0, 0, 10)
            };
            btPanel.Children.Add(_txtBattThresholdInfo);

            var btRow = new WrapPanel { VerticalAlignment = VerticalAlignment.Center };
            _chkBattThreshold = new CheckBox
            {
                Style = (Style)Resources["ToggleSwitch"],
                IsChecked = _settings.BatteryCareAlertEnabled,
                Margin = new Thickness(0, 0, 10, 0)
            };
            btRow.Children.Add(_chkBattThreshold);
            btRow.Children.Add(new TextBlock
            {
                Text = "Aktifkan Threshold / Smart Alert",
                FontSize = 12,
                FontWeight = FontWeights.SemiBold,
                Foreground = ModernTheme.TextPrimary,
                VerticalAlignment = VerticalAlignment.Center,
                Margin = new Thickness(0, 0, 18, 0)
            });
            btRow.Children.Add(new TextBlock
            {
                Text = "Mulai Cas (%):",
                FontSize = 11.5,
                Foreground = ModernTheme.TextSecondary,
                VerticalAlignment = VerticalAlignment.Center,
                Margin = new Thickness(0, 0, 6, 0)
            });
            _txtBattStartPct = new TextBox
            {
                Text = _settings.BatteryCareStartPct.ToString(),
                Width = 64,
                HorizontalContentAlignment = HorizontalAlignment.Center,
                Margin = new Thickness(0, 0, 14, 0)
            };
            btRow.Children.Add(_txtBattStartPct);
            btRow.Children.Add(new TextBlock
            {
                Text = "Berhenti Cas (%):",
                FontSize = 11.5,
                Foreground = ModernTheme.TextSecondary,
                VerticalAlignment = VerticalAlignment.Center,
                Margin = new Thickness(0, 0, 6, 0)
            });
            _txtBattStopPct = new TextBox
            {
                Text = _settings.BatteryCareStopPct.ToString(),
                Width = 64,
                HorizontalContentAlignment = HorizontalAlignment.Center,
                Margin = new Thickness(0, 0, 14, 0)
            };
            btRow.Children.Add(_txtBattStopPct);

            var btnApplyBatt = CreateButton("Terapkan Batas Baterai", ModernTheme.AccentGreen, ModernTheme.AccentGreen);
            btnApplyBatt.Padding = new Thickness(12, 6, 12, 6);
            btnApplyBatt.FontSize = 11.5;
            btnApplyBatt.Click += delegate
            {
                bool en = _chkBattThreshold.IsChecked == true;
                int startPct = ParseInt(_txtBattStartPct.Text, 40);
                int stopPct = ParseInt(_txtBattStopPct.Text, 80);
                _settings.BatteryCareAlertEnabled = en;
                _settings.BatteryCareStartPct = startPct;
                _settings.BatteryCareStopPct = stopPct;
                _settings.Save();
                string msg = BatteryChargeThreshold.ApplyThreshold(_hardware, en, startPct, stopPct);
                Log(msg);
                RefreshHealthReportAsync(false);
                if (_chkUseToast.IsChecked == true)
                    ShowToastNotification("ATunnerCode • Battery Care", "Pengaturan Batas Baterai Disimpan", msg, ModernTheme.AccentGreen);
            };
            btRow.Children.Add(btnApplyBatt);
            btPanel.Children.Add(btRow);
            stack.Children.Add(_battThreshCard);

            // Service Transparency Audit Card (2-column grid populated dynamically)
            var auditCard = CreateGroupCard("Transparansi Service & Akses Sistem");
            _serviceAuditPanel = (StackPanel)auditCard.Child;
            _serviceAuditPanel.Children.Add(new TextBlock
            {
                Text = "ATunnerCode tidak memasang driver kernel Ring-0 tersembunyi dan tidak mengirim data keluar. Status nyata service & modul yang diaudit:",
                FontSize = 11.8,
                Foreground = ModernTheme.TextSecondary,
                TextWrapping = TextWrapping.Wrap,
                Margin = new Thickness(0, 0, 0, 10)
            });
            stack.Children.Add(auditCard);

            return stack;
        }

        private UIElement BuildActivityPage()
        {
            var stack = new StackPanel();
            stack.Children.Add(CreatePageHeader(
                "Activity & Insights (Privacy-First Screen Time)",
                "Pelacak aktivitas lokal berbasis nama proses & waktu idle (GetForegroundWindow + GetLastInputInfo setiap 5 detik). Tidak ada keylogger, tidak ada screenshot, dan tidak membaca URL/judul tab."));

            // Top Summary Strip
            var topGrid = new UniformGrid { Columns = 3, Margin = new Thickness(0, 0, 0, 12) };

            _txtActTodayTotal = new TextBlock { Text = "0m", FontSize = 20, FontWeight = FontWeights.Bold, Foreground = ModernTheme.AccentVolt };
            ModernTheme.SetTabular(_txtActTodayTotal);
            _txtActCurrentApp = new TextBlock { Text = "Aplikasi aktif: Memantau...", FontSize = 11.2, Foreground = ModernTheme.TextSecondary, Margin = new Thickness(0, 4, 0, 0), TextTrimming = TextTrimming.CharacterEllipsis };
            topGrid.Children.Add(CreateMetricCard("Total Screen Time Hari Ini", _txtActTodayTotal, _txtActCurrentApp, new Thickness(0, 0, 6, 0)));

            _txtActDominant = new TextBlock { Text = "Work / Coding", FontSize = 18, FontWeight = FontWeights.Bold, Foreground = ModernTheme.AccentBlue };
            _txtActSummary7d = new TextBlock { Text = "Mengumpulkan data 7 hari...", FontSize = 11.2, Foreground = ModernTheme.TextSecondary, Margin = new Thickness(0, 4, 0, 0), TextWrapping = TextWrapping.Wrap };
            topGrid.Children.Add(CreateMetricCard("Konteks Dominan & Saran", _txtActDominant, _txtActSummary7d, new Thickness(3, 0, 3, 0)));

            _txtActPowerRatio = new TextBlock { Text = "--% AC / --% Bat", FontSize = 18, FontWeight = FontWeights.Bold, Foreground = ModernTheme.AccentGreen };
            ModernTheme.SetTabular(_txtActPowerRatio);
            var ratioSub = new TextBlock { Text = "Proporsi pemakaian daya hari ini", FontSize = 11.2, Foreground = ModernTheme.TextSecondary, Margin = new Thickness(0, 4, 0, 0) };
            topGrid.Children.Add(CreateMetricCard("Pola Daya (AC vs Baterai)", _txtActPowerRatio, ratioSub, new Thickness(6, 0, 0, 0)));

            stack.Children.Add(topGrid);

            // Split: Left Category Breakdown | Right Top Apps
            var split = new Grid { Margin = new Thickness(0, 0, 0, 12) };
            split.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            split.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });

            var catCard = CreateGroupCard("Distribusi Kategori Hari Ini");
            catCard.Margin = new Thickness(0, 0, 6, 0);
            _actCategoryBarsPanel = (StackPanel)catCard.Child;
            Grid.SetColumn(catCard, 0);
            split.Children.Add(catCard);

            var appsCard = CreateGroupCard("Aplikasi Teratas Hari Ini");
            appsCard.Margin = new Thickness(6, 0, 0, 0);
            _actTopAppsPanel = (StackPanel)appsCard.Child;
            Grid.SetColumn(appsCard, 1);
            split.Children.Add(appsCard);

            stack.Children.Add(split);

            // Controls Card
            var ctrlCard = CreateGroupCard("Kontrol Privacy-First Tracker");
            var ctrlPanel = (StackPanel)ctrlCard.Child;
            var ctrlRow = new WrapPanel { VerticalAlignment = VerticalAlignment.Center };

            _chkScreenTimeEnabled = new CheckBox
            {
                Style = (Style)Resources["ToggleSwitch"],
                IsChecked = _settings.ScreenTimeEnabled,
                Margin = new Thickness(0, 0, 10, 0)
            };
            _chkScreenTimeEnabled.Click += delegate
            {
                _settings.ScreenTimeEnabled = (_chkScreenTimeEnabled.IsChecked == true);
                _settings.Save();
                Log(_settings.ScreenTimeEnabled ? "Screen Time Tracker diaktifkan." : "Screen Time Tracker dijeda.");
            };
            ctrlRow.Children.Add(_chkScreenTimeEnabled);
            ctrlRow.Children.Add(new TextBlock
            {
                Text = "Aktifkan Tracker Lokal (5 detik, simpan ke ATunnerCode.screentime.json)",
                FontSize = 12,
                Foreground = ModernTheme.TextPrimary,
                VerticalAlignment = VerticalAlignment.Center,
                Margin = new Thickness(0, 0, 18, 0)
            });

            var btnRefreshAct = CreateButton("Refresh", ModernTheme.AccentBlue, ModernTheme.AccentBlue);
            btnRefreshAct.Padding = new Thickness(12, 6, 12, 6);
            btnRefreshAct.FontSize = 11.5;
            btnRefreshAct.Margin = new Thickness(0, 0, 8, 0);
            btnRefreshAct.Click += delegate { RefreshActivityUi(); };
            ctrlRow.Children.Add(btnRefreshAct);

            var btnResetAct = CreateButton("Reset Hari Ini", ModernTheme.BgCardElevated, ModernTheme.BorderHover);
            btnResetAct.Padding = new Thickness(12, 6, 12, 6);
            btnResetAct.FontSize = 11.5;
            btnResetAct.Click += delegate
            {
                _screenTime.ResetToday();
                RefreshActivityUi();
                Log("Data Screen Time hari ini direset.");
            };
            ctrlRow.Children.Add(btnResetAct);

            ctrlPanel.Children.Add(ctrlRow);
            stack.Children.Add(ctrlCard);

            // Gemini AI Smart Preset Advisor (BYOK + DPAPI Encrypted)
            var aiCard = CreateGroupCard("Gemini AI Smart Preset Advisor (BYOK • Terenkripsi DPAPI)");
            var aiPanel = (StackPanel)aiCard.Child;
            aiPanel.Children.Add(new TextBlock
            {
                Text = "Masukkan Gemini API Key Anda sendiri (disimpan terenkripsi di Windows DPAPI, tidak dikirim ke server lain). AI membaca ringkasan Screen Time + profil hardware untuk memberi rekomendasi preset aman.",
                FontSize = 11.5,
                Foreground = ModernTheme.TextSecondary,
                TextWrapping = TextWrapping.Wrap,
                Margin = new Thickness(0, 0, 0, 10)
            });

            var keyRow = new Grid { Margin = new Thickness(0, 0, 0, 10) };
            keyRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            keyRow.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            keyRow.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            _txtGeminiKey = new PasswordBox
            {
                Background = ModernTheme.BgInput,
                Foreground = ModernTheme.TextPrimary,
                BorderBrush = ModernTheme.BorderSubtle,
                BorderThickness = new Thickness(1),
                Padding = new Thickness(10, 7, 10, 7),
                FontSize = 12.5,
                Margin = new Thickness(0, 0, 8, 0)
            };
            if (!string.IsNullOrEmpty(_settings.EncryptedGeminiApiKey))
                _txtGeminiKey.Password = GeminiAdvisor.DecryptApiKey(_settings.EncryptedGeminiApiKey);
            Grid.SetColumn(_txtGeminiKey, 0);

            var btnSaveKey = CreateButton("Simpan Key (DPAPI)", ModernTheme.BgCardElevated, ModernTheme.BorderHover);
            btnSaveKey.Padding = new Thickness(12, 7, 12, 7);
            btnSaveKey.FontSize = 11.5;
            btnSaveKey.Margin = new Thickness(0, 0, 8, 0);
            btnSaveKey.Click += delegate
            {
                _settings.EncryptedGeminiApiKey = GeminiAdvisor.EncryptApiKey(_txtGeminiKey.Password);
                _settings.Save();
                Log(string.IsNullOrEmpty(_settings.EncryptedGeminiApiKey)
                    ? "Gemini API Key dihapus."
                    : "Gemini API Key disimpan terenkripsi dengan Windows DPAPI.");
            };
            Grid.SetColumn(btnSaveKey, 1);

            var btnAskAi = CreateButton("Minta Rekomendasi AI", ModernTheme.AccentVolt, ModernTheme.AccentVolt);
            btnAskAi.Padding = new Thickness(14, 7, 14, 7);
            btnAskAi.FontSize = 11.5;
            btnAskAi.Click += delegate { RequestAiRecommendationAsync(); };
            Grid.SetColumn(btnAskAi, 2);

            keyRow.Children.Add(_txtGeminiKey);
            keyRow.Children.Add(btnSaveKey);
            keyRow.Children.Add(btnAskAi);
            aiPanel.Children.Add(keyRow);

            _txtAiResult = new TextBlock
            {
                Text = "Belum ada rekomendasi AI di sesi ini. Klik 'Minta Rekomendasi AI' untuk menganalisis konteks laptop Anda.",
                FontSize = 11.8,
                Foreground = ModernTheme.TextSecondary,
                TextWrapping = TextWrapping.Wrap,
                LineHeight = 17
            };
            aiPanel.Children.Add(_txtAiResult);

            // Modern Structured AI Output Card
            _aiStructuredCard = new Border
            {
                Background = ModernTheme.BgInput,
                BorderBrush = ModernTheme.BorderSubtle,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(10),
                Padding = new Thickness(14),
                Margin = new Thickness(0, 4, 0, 0),
                Visibility = Visibility.Collapsed
            };
            var aiInner = new StackPanel();

            var metricStrip = new UniformGrid { Columns = 4, Margin = new Thickness(0, 0, 0, 12) };
            _txtAiMode = new TextBlock { Text = "--", FontSize = 14.5, FontWeight = FontWeights.Bold, Foreground = ModernTheme.AccentVolt };
            _txtAiTdp = new TextBlock { Text = "--W / --W", FontSize = 14.5, FontWeight = FontWeights.Bold, Foreground = ModernTheme.AccentBlue };
            _txtAiEpp = new TextBlock { Text = "--", FontSize = 14.5, FontWeight = FontWeights.Bold, Foreground = ModernTheme.AccentGreen };
            _txtAiRam = new TextBlock { Text = ">= --%", FontSize = 14.5, FontWeight = FontWeights.Bold, Foreground = ModernTheme.AccentAmber };
            ModernTheme.SetTabular(_txtAiTdp);
            ModernTheme.SetTabular(_txtAiEpp);
            ModernTheme.SetTabular(_txtAiRam);

            metricStrip.Children.Add(CreateAiStatPill("MODE DISARANKAN", _txtAiMode, new Thickness(0, 0, 6, 0)));
            metricStrip.Children.Add(CreateAiStatPill("BATAS DAYA (PL1/PL2)", _txtAiTdp, new Thickness(3, 0, 3, 0)));
            metricStrip.Children.Add(CreateAiStatPill("SHIFTER EPP", _txtAiEpp, new Thickness(3, 0, 3, 0)));
            metricStrip.Children.Add(CreateAiStatPill("AUTO-CLEAN RAM", _txtAiRam, new Thickness(6, 0, 0, 0)));
            aiInner.Children.Add(metricStrip);

            var reasonBox = new Border
            {
                Background = ModernTheme.BgSidebar,
                BorderBrush = ModernTheme.BorderSubtle,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(8),
                Padding = new Thickness(12, 10, 12, 10),
                Margin = new Thickness(0, 0, 0, 10)
            };
            var reasonStack = new StackPanel();
            var reasonHdr = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 0, 0, 4) };
            var sparkIc = UiIcons.CreateIcon(UiIcons.Spark, ModernTheme.AccentVolt, 13);
            sparkIc.VerticalAlignment = VerticalAlignment.Center;
            sparkIc.Margin = new Thickness(0, 0, 6, 0);
            reasonHdr.Children.Add(sparkIc);
            reasonHdr.Children.Add(new TextBlock
            {
                Text = "Analisis Konteks AI",
                FontSize = 11.5,
                FontWeight = FontWeights.SemiBold,
                Foreground = ModernTheme.TextPrimary
            });
            reasonStack.Children.Add(reasonHdr);
            _txtAiReasoning = new TextBlock
            {
                Text = "",
                FontSize = 12,
                Foreground = ModernTheme.TextSecondary,
                TextWrapping = TextWrapping.Wrap,
                LineHeight = 17.5
            };
            reasonStack.Children.Add(_txtAiReasoning);
            reasonBox.Child = reasonStack;
            aiInner.Children.Add(reasonBox);

            _aiNotesPanel = new StackPanel { Margin = new Thickness(0, 0, 0, 12) };
            aiInner.Children.Add(_aiNotesPanel);

            var footerRow = new Grid();
            _btnApplyAi = CreateButton("Terapkan Saran AI ke Sistem", ModernTheme.AccentVolt, ModernTheme.AccentVolt);
            _btnApplyAi.HorizontalAlignment = HorizontalAlignment.Left;
            _btnApplyAi.Click += delegate
            {
                if (_latestAiRec == null || !_latestAiRec.Success) return;
                T480sProfile prof = GeminiAdvisor.ParseProfileEnum(_latestAiRec.RecommendedMode);
                _settings.AutoCleanThresholdPercent = _latestAiRec.RamAutoCleanThresholdPct;
                _txtThreshold.Text = _latestAiRec.RamAutoCleanThresholdPct.ToString();
                _settings.Save();
                ApplyPowerProfileAsync(prof);
                Log(string.Format("Saran AI diterapkan: Mode={0}, PL1={1}W, PL2={2}W, RAM Threshold={3}%",
                    prof, _latestAiRec.SuggestedPl1Watts, _latestAiRec.SuggestedPl2Watts, _latestAiRec.RamAutoCleanThresholdPct));
            };
            footerRow.Children.Add(_btnApplyAi);
            footerRow.Children.Add(new TextBlock
            {
                Text = "Divalidasi Safety Guardrails (ClampToSafeBounds)",
                FontSize = 10.8,
                Foreground = ModernTheme.TextMuted,
                HorizontalAlignment = HorizontalAlignment.Right,
                VerticalAlignment = VerticalAlignment.Center
            });
            aiInner.Children.Add(footerRow);

            _aiStructuredCard.Child = aiInner;
            aiPanel.Children.Add(_aiStructuredCard);

            stack.Children.Add(aiCard);

            RefreshActivityUi();
            return stack;
        }

        private Border CreateAiStatPill(string label, TextBlock valueBlock, Thickness margin)
        {
            var b = new Border
            {
                Background = ModernTheme.BgSidebar,
                BorderBrush = ModernTheme.BorderSubtle,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(8),
                Padding = new Thickness(10, 8, 10, 8),
                Margin = margin
            };
            var st = new StackPanel();
            st.Children.Add(new TextBlock
            {
                Text = label,
                FontSize = 9.5,
                FontWeight = FontWeights.SemiBold,
                Foreground = ModernTheme.TextMuted,
                Margin = new Thickness(0, 0, 0, 3)
            });
            st.Children.Add(valueBlock);
            b.Child = st;
            return b;
        }

        private void CheckForUpdateAsync()
        {
            ThreadPool.QueueUserWorkItem(delegate
            {
                var res = UpdateChecker.CheckForUpdate(_settings);
                if (res != null && res.UpdateAvailable)
                {
                    Dispatcher.BeginInvoke(new Action(delegate
                    {
                        _latestReleaseUrl = res.ReleaseUrl;
                        _txtUpdateBanner.Text = string.Format("Update Tersedia: v{0} (Saat ini v{1}) — Klik untuk download di GitHub Releases.",
                            res.LatestVersion, UpdateChecker.CurrentVersion);
                        _updateBanner.Visibility = Visibility.Visible;
                    }));
                }
            });
        }

        private void RequestAiRecommendationAsync()
        {
            string key = _txtGeminiKey != null ? _txtGeminiKey.Password : "";
            if (string.IsNullOrEmpty(key) && !string.IsNullOrEmpty(_settings.EncryptedGeminiApiKey))
                key = GeminiAdvisor.DecryptApiKey(_settings.EncryptedGeminiApiKey);

            string domCat;
            bool mostlyBatt;
            string summary7d = _screenTime.Get7DaySummaryText(out domCat, out mostlyBatt);
            var snap = MemoryEngine.GetSnapshot();
            bool onAc = _cpuMonitor.Sample().IsOnAc;

            RunBackgroundTask("Meminta rekomendasi preset dari Gemini AI...", ModernTheme.AccentVolt, delegate(Action<int, string> report)
            {
                report(45, "Mengirim ringkasan hardware & screen time lokal ke Gemini Interactions API...");
                var rec = GeminiAdvisor.RequestRecommendation(key, _hardware, summary7d, domCat, (int)snap.LoadPercent, onAc);
                Dispatcher.BeginInvoke(new Action(delegate
                {
                    _latestAiRec = rec;
                    if (rec.Success)
                    {
                        _txtAiResult.Visibility = Visibility.Collapsed;
                        _aiStructuredCard.Visibility = Visibility.Visible;
                        _txtAiMode.Text = rec.RecommendedMode;
                        _txtAiTdp.Text = string.Format("{0}W / {1}W", rec.SuggestedPl1Watts, rec.SuggestedPl2Watts);
                        _txtAiEpp.Text = rec.SuggestedEpp.ToString();
                        _txtAiRam.Text = string.Format(">= {0}%", rec.RamAutoCleanThresholdPct);
                        _txtAiReasoning.Text = rec.ReasoningId;

                        _aiNotesPanel.Children.Clear();
                        foreach (string note in rec.SafetyNotes)
                        {
                            var nBorder = new Border
                            {
                                Background = ModernTheme.BgCardElevated,
                                BorderBrush = ModernTheme.BorderSubtle,
                                BorderThickness = new Thickness(1),
                                CornerRadius = new CornerRadius(6),
                                Padding = new Thickness(10, 6, 10, 6),
                                Margin = new Thickness(0, 0, 0, 5)
                            };
                            var nStack = new StackPanel { Orientation = Orientation.Horizontal };
                            nStack.Children.Add(new Ellipse
                            {
                                Width = 6,
                                Height = 6,
                                Fill = ModernTheme.AccentAmber,
                                VerticalAlignment = VerticalAlignment.Center,
                                Margin = new Thickness(0, 0, 8, 0)
                            });
                            nStack.Children.Add(new TextBlock
                            {
                                Text = note,
                                FontSize = 11.2,
                                Foreground = ModernTheme.TextSecondary,
                                TextWrapping = TextWrapping.Wrap
                            });
                            nBorder.Child = nStack;
                            _aiNotesPanel.Children.Add(nBorder);
                        }
                        Log("Rekomendasi Gemini AI diterima: " + rec.RecommendedMode);
                    }
                    else
                    {
                        _aiStructuredCard.Visibility = Visibility.Collapsed;
                        _txtAiResult.Visibility = Visibility.Visible;
                        _txtAiResult.Text = "Gagal: " + rec.ErrorMessage;
                        _txtAiResult.Foreground = ModernTheme.AccentAmber;
                        Log("Gemini AI Advisor: " + rec.ErrorMessage);
                    }
                }));
                return rec.Success ? "Rekomendasi Gemini AI siap diterapkan!" : "Permintaan Gemini AI selesai dengan catatan.";
            });
        }

        private void RefreshActivityUi()
        {
            if (_txtActTodayTotal == null) return;
            var snap = _screenTime.GetTodaySnapshot();
            _txtActTodayTotal.Text = ScreenTimeEngine.FormatDuration(snap.TotalSeconds);
            _txtActCurrentApp.Text = string.Format("Aktif: {0} ({1})", _screenTime.CurrentProcess, _screenTime.CurrentCategory);

            string domCat;
            bool mostlyBatt;
            string summary7d = _screenTime.Get7DaySummaryText(out domCat, out mostlyBatt);
            _txtActDominant.Text = domCat;
            _txtActSummary7d.Text = summary7d;

            if (snap.TotalSeconds > 0)
            {
                int acPct = (int)Math.Round(snap.AcSeconds * 100.0 / snap.TotalSeconds);
                int batPct = 100 - acPct;
                _txtActPowerRatio.Text = string.Format("{0}% AC / {1}% Bat", acPct, batPct);
            }
            else
            {
                _txtActPowerRatio.Text = "0% AC / 0% Bat";
            }

            while (_actCategoryBarsPanel.Children.Count > 1)
                _actCategoryBarsPanel.Children.RemoveAt(1);

            string[] cats = new string[]
            {
                ScreenTimeEngine.CatWork,
                ScreenTimeEngine.CatMedia,
                ScreenTimeEngine.CatGaming,
                ScreenTimeEngine.CatIdle,
                ScreenTimeEngine.CatOther
            };
            SolidColorBrush[] colors = new SolidColorBrush[]
            {
                ModernTheme.AccentBlue,
                ModernTheme.AccentVolt,
                ModernTheme.AccentAmber,
                ModernTheme.TextMuted,
                ModernTheme.AccentGreen
            };

            int totalSec = Math.Max(1, snap.TotalSeconds);
            for (int i = 0; i < cats.Length; i++)
            {
                int sec = snap.CategorySeconds.ContainsKey(cats[i]) ? snap.CategorySeconds[cats[i]] : 0;
                double ratio = Math.Min(1.0, (double)sec / totalSec);
                var row = new StackPanel { Margin = new Thickness(0, 0, 0, 8) };
                var lblRow = new Grid { Margin = new Thickness(0, 0, 0, 3) };
                lblRow.Children.Add(new TextBlock { Text = cats[i], FontSize = 11.8, Foreground = ModernTheme.TextPrimary, HorizontalAlignment = HorizontalAlignment.Left });
                var durTb = new TextBlock { Text = ScreenTimeEngine.FormatDuration(sec), FontSize = 11.8, FontWeight = FontWeights.SemiBold, Foreground = colors[i], HorizontalAlignment = HorizontalAlignment.Right };
                ModernTheme.SetTabular(durTb);
                lblRow.Children.Add(durTb);
                row.Children.Add(lblRow);

                var track = new Grid { Height = 6 };
                track.Children.Add(new Border { Background = ModernTheme.BgInput, CornerRadius = new CornerRadius(3) });
                var barGrid = new Grid();
                barGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(Math.Max(0.01, ratio), GridUnitType.Star) });
                barGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(Math.Max(0.01, 1.0 - ratio), GridUnitType.Star) });
                var fill = new Border { Background = colors[i], CornerRadius = new CornerRadius(3) };
                Grid.SetColumn(fill, 0);
                barGrid.Children.Add(fill);
                track.Children.Add(barGrid);
                row.Children.Add(track);
                _actCategoryBarsPanel.Children.Add(row);
            }

            while (_actTopAppsPanel.Children.Count > 1)
                _actTopAppsPanel.Children.RemoveAt(1);

            var topApps = _screenTime.GetTodayTopApps(6);
            if (topApps.Count == 0)
            {
                _actTopAppsPanel.Children.Add(new TextBlock
                {
                    Text = "Belum ada aplikasi tercatat hari ini. Gunakan laptop beberapa detik dan tracker akan mencatat otomatis.",
                    FontSize = 11.5,
                    Foreground = ModernTheme.TextMuted,
                    TextWrapping = TextWrapping.Wrap
                });
            }
            else
            {
                foreach (var app in topApps)
                {
                    var item = new Border
                    {
                        Background = ModernTheme.BgInput,
                        BorderBrush = ModernTheme.BorderSubtle,
                        BorderThickness = new Thickness(1),
                        CornerRadius = new CornerRadius(6),
                        Padding = new Thickness(10, 6, 10, 6),
                        Margin = new Thickness(0, 0, 0, 6)
                    };
                    var g = new Grid();
                    g.Children.Add(new TextBlock
                    {
                        Text = string.Format("{0}  •  {1}", app.ProcessName, app.Category),
                        FontSize = 11.5,
                        Foreground = ModernTheme.TextPrimary,
                        HorizontalAlignment = HorizontalAlignment.Left,
                        VerticalAlignment = VerticalAlignment.Center
                    });
                    var dur = new TextBlock
                    {
                        Text = ScreenTimeEngine.FormatDuration(app.Seconds),
                        FontSize = 11.5,
                        FontWeight = FontWeights.SemiBold,
                        Foreground = ModernTheme.AccentVolt,
                        HorizontalAlignment = HorizontalAlignment.Right,
                        VerticalAlignment = VerticalAlignment.Center
                    };
                    ModernTheme.SetTabular(dur);
                    g.Children.Add(dur);
                    item.Child = g;
                    _actTopAppsPanel.Children.Add(item);
                }
            }
        }

        private Border CreateHealthCard(string title, string iconData, SolidColorBrush accent, TextBlock body, Thickness margin)
        {
            var card = new Border
            {
                Background = ModernTheme.BgCard,
                BorderBrush = ModernTheme.BorderSubtle,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(10),
                Padding = new Thickness(14),
                Margin = margin
            };
            var st = new StackPanel();
            var hdr = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 0, 0, 8) };
            var ic = UiIcons.CreateIcon(iconData, accent, 15);
            ic.VerticalAlignment = VerticalAlignment.Center;
            ic.Margin = new Thickness(0, 0, 7, 0);
            hdr.Children.Add(ic);
            hdr.Children.Add(new TextBlock
            {
                Text = title,
                FontSize = 13,
                FontWeight = FontWeights.SemiBold,
                Foreground = ModernTheme.TextPrimary,
                VerticalAlignment = VerticalAlignment.Center
            });
            st.Children.Add(hdr);
            st.Children.Add(body);
            card.Child = st;
            return card;
        }

        private void RefreshHealthReportAsync(bool showProgress)
        {
            Action<Action<int, string>> runScan = delegate(Action<int, string> report)
            {
                if (report != null) report(35, "Memeriksa baterai, SMART SSD, Event ID 37 & OS...");
                var rep = _healthEngine.CollectReport(_throttleStop.IsAvailable);
                Dispatcher.BeginInvoke(new Action(delegate
                {
                    _txtHealthScore.Text = rep.Score + "/100";
                    _txtHealthScore.Foreground = rep.Score >= 85
                        ? ModernTheme.AccentGreen
                        : (rep.Score >= 65 ? ModernTheme.AccentAmber : ModernTheme.AccentRed);
                    _txtHealthAdvice.Text = string.Join(Environment.NewLine, rep.Recommendations);

                    string battStatus = rep.BatteryWearPct <= 15 ? "Prima" : (rep.BatteryWearPct <= 30 ? "Baik (Wajar)" : "Perlu Kalibrasi / Ganti");
                    _txtBattHealth.Text = rep.DesignCapacityMwh > 0
                        ? string.Format("ID Baterai: {0}\nKapasitas: {1:N0} / {2:N0} mWh\nWear Level: {3:0.0}% ({4})\nSiklus Cas: {5}x\nTips: Jaga di 20%–80% untuk awet.",
                            rep.BatteryId, rep.FullChargeCapacityMwh, rep.DesignCapacityMwh, rep.BatteryWearPct, battStatus, rep.CycleCount)
                        : "Data baterai tidak terdeteksi.";

                    string smartLine = rep.SsdSmartSupported
                        ? string.Format("Suhu SSD: {0}°C  •  Wear: {1}%\nJam Nyala: {2:N0} jam", rep.SsdTempC, rep.SsdWearPct, rep.SsdPowerOnHours)
                        : "SMART SSD: Butuh Admin / NVMe driver.";
                    _txtSsdHealth.Text = string.Format("Drive Sistem: {0:0.0} GB bebas / {1:0.0} GB ({2:0.0}%)\n{3}",
                        rep.SystemDriveFreeGb, rep.SystemDriveTotalGb, rep.SystemDriveFreePct, smartLine);

                    double? liveTemp = _cpuTempHistory.Count > 0 && _cpuTempHistory[_cpuTempHistory.Count - 1] > 0
                        ? (double?)_cpuTempHistory[_cpuTempHistory.Count - 1]
                        : rep.AcpiTempC;
                    string acpiLine = liveTemp.HasValue ? string.Format("{0:0.0}°C", liveTemp.Value) : "Tidak diekspos BIOS";
                    string idleLine = rep.IdleAvgTempC.HasValue ? string.Format("{0:0.0}°C", rep.IdleAvgTempC.Value) : "--";
                    string peakLine = rep.PeakTempC.HasValue ? string.Format("{0:0.0}°C", rep.PeakTempC.Value) : "--";
                    string tsStatus = _throttleStop.IsAvailable ? "Terhubung (Intel Tier-2)" : "Tier-1 Universal (Windows)";
                    _txtThermalHealth.Text = string.Format("Suhu Live: {0}  •  Idle: {1}  •  Peak: {2}\nEvent ID 37 (7 hari): {3}x  •  AC Throttle: {4}x\nStress >=88°C: {5}x  •  Power: {6}\nCPU Max Spec: {7:0.0} GHz ({8}W)",
                        acpiLine, idleLine, peakLine, rep.ThrottleEvents7Days, rep.ContextThrottleCount,
                        rep.HighTempStressCount, tsStatus, _hardware.MaxTurboGhz, _hardware.BaselineTdpWatts);

                    SolidColorBrush tBrush = rep.ThermalStatusLevel == "REPASTA"
                        ? ModernTheme.AccentRed
                        : (rep.ThermalStatusLevel == "HANGAT" ? ModernTheme.AccentAmber : ModernTheme.AccentGreen);
                    _thermalStatusPill.BorderBrush = tBrush;
                    _txtThermalStatusBadge.Foreground = tBrush;
                    _txtThermalStatusBadge.Text = string.IsNullOrEmpty(rep.RepasteChecklist)
                        ? rep.ThermalStatusLabel
                        : string.Format("{0}\n{1}", rep.ThermalStatusLabel, rep.RepasteChecklist);

                    _txtOsHealth.Text = string.Format("Uptime Windows: {0:0.0} hari\nSampah Temp: {1:0.0} MB\nPending Reboot: {2}",
                        rep.UptimeDays, rep.TempJunkMb, rep.RebootRequired ? "Ya (Perlu Restart)" : "Tidak");

                    while (_serviceAuditPanel.Children.Count > 2)
                        _serviceAuditPanel.Children.RemoveAt(2);

                    var btStatus = BatteryChargeThreshold.Detect(_hardware);
                    if (btStatus.HardwareSupported)
                    {
                        _battThreshCard.Visibility = Visibility.Visible;
                        _txtBattThresholdInfo.Text = string.Format("Backend: {0}  •  {1}", btStatus.BackendName, btStatus.Notes);
                        _txtBattStartPct.Text = btStatus.StartPercent.ToString();
                        _txtBattStopPct.Text = btStatus.StopPercent.ToString();
                    }
                    else
                    {
                        _battThreshCard.Visibility = Visibility.Collapsed;
                    }

                    var auditGrid = new UniformGrid { Columns = 2 };
                    foreach (var kv in rep.ServiceAudit)
                    {
                        var itemCard = new Border
                        {
                            Background = ModernTheme.BgInput,
                            BorderBrush = ModernTheme.BorderSubtle,
                            BorderThickness = new Thickness(1),
                            CornerRadius = new CornerRadius(6),
                            Padding = new Thickness(10, 7, 10, 7),
                            Margin = new Thickness(0, 0, 8, 6)
                        };
                        var row = new Grid();
                        row.Children.Add(new TextBlock { Text = kv.Key, FontSize = 11.5, Foreground = ModernTheme.TextPrimary, HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Center });
                        row.Children.Add(new TextBlock { Text = kv.Value, FontSize = 11.5, FontWeight = FontWeights.SemiBold, Foreground = ModernTheme.AccentVolt, HorizontalAlignment = HorizontalAlignment.Right, VerticalAlignment = VerticalAlignment.Center });
                        itemCard.Child = row;
                        auditGrid.Children.Add(itemCard);
                    }
                    _serviceAuditPanel.Children.Add(auditGrid);
                }));
            };

            if (showProgress)
            {
                RunBackgroundTask("Memindai kesehatan hardware & service...", ModernTheme.AccentBlue, delegate(Action<int, string> report)
                {
                    runScan(report);
                    return "Pemindaian kesehatan sistem selesai!";
                });
            }
            else
            {
                ThreadPool.QueueUserWorkItem(delegate { runScan(null); });
            }
        }

        // ==================== SHARED UI HELPERS ====================
        private UIElement CreatePageHeader(string title, string subtitle)
        {
            var st = new StackPanel { Margin = new Thickness(0, 0, 0, 16) };
            st.Children.Add(new TextBlock
            {
                Text = title,
                FontSize = 20,
                FontWeight = FontWeights.Bold,
                Foreground = ModernTheme.TextPrimary
            });
            st.Children.Add(new TextBlock
            {
                Text = subtitle,
                FontSize = 12.5,
                Foreground = ModernTheme.TextSecondary,
                TextWrapping = TextWrapping.Wrap,
                Margin = new Thickness(0, 4, 0, 0),
                LineHeight = 18
            });
            return st;
        }

        private Border CreateGroupCard(string title)
        {
            var card = new Border
            {
                Background = ModernTheme.BgCard,
                BorderBrush = ModernTheme.BorderSubtle,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(10),
                Padding = new Thickness(18, 16, 18, 16),
                Margin = new Thickness(0, 0, 0, 16)
            };
            var st = new StackPanel();
            st.Children.Add(new TextBlock
            {
                Text = title,
                FontSize = 14,
                FontWeight = FontWeights.SemiBold,
                Foreground = ModernTheme.TextPrimary,
                Margin = new Thickness(0, 0, 0, 12)
            });
            card.Child = st;
            return card;
        }

        private StackPanel CreateSettingLabel(string title, string desc)
        {
            var st = new StackPanel { Margin = new Thickness(0, 0, 16, 0), VerticalAlignment = VerticalAlignment.Center };
            st.Children.Add(new TextBlock
            {
                Text = title,
                FontSize = 13,
                FontWeight = FontWeights.SemiBold,
                Foreground = ModernTheme.TextPrimary
            });
            st.Children.Add(new TextBlock
            {
                Text = desc,
                FontSize = 11.5,
                Foreground = ModernTheme.TextSecondary,
                TextWrapping = TextWrapping.Wrap,
                Margin = new Thickness(0, 2, 0, 0)
            });
            return st;
        }

        private Grid CreateControlRow(StackPanel parent, string title, string desc)
        {
            var grid = new Grid { Margin = new Thickness(0, 6, 0, 10) };
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            grid.Children.Add(CreateSettingLabel(title, desc));
            parent.Children.Add(grid);
            parent.Children.Add(CreateDivider());
            return grid;
        }

        private CheckBox CreateToggleRow(StackPanel parent, string title, string desc, bool isLast = false)
        {
            var grid = new Grid { Margin = new Thickness(0, 6, 0, 6) };
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            grid.Children.Add(CreateSettingLabel(title, desc));

            var chk = new CheckBox
            {
                Style = (Style)Resources["ToggleSwitch"],
                VerticalAlignment = VerticalAlignment.Center
            };
            Grid.SetColumn(chk, 1);
            grid.Children.Add(chk);

            parent.Children.Add(grid);
            if (!isLast) parent.Children.Add(CreateDivider());
            return chk;
        }

        private Border CreateDivider()
        {
            return new Border
            {
                Height = 1,
                Background = ModernTheme.BorderSubtle,
                Margin = new Thickness(0, 6, 0, 6),
                Opacity = 0.6
            };
        }

        private Button CreateButton(string text, SolidColorBrush bg, SolidColorBrush border)
        {
            return new Button
            {
                Content = text,
                Style = (Style)Resources["ModernButton"],
                Background = bg,
                BorderBrush = border
            };
        }

        // ==================== LOGIC, TELEMETRY, NOTIFICATIONS & TRAY ====================
        private void LoadSettingsToUi()
        {
            var areas = (MemoryArea)_settings.SelectedMemoryAreas;
            _chkWorkingSet.IsChecked = (areas & MemoryArea.WorkingSet) != 0;
            _chkStandby.IsChecked = (areas & MemoryArea.StandbyList) != 0;
            _chkStandbyLow.IsChecked = (areas & MemoryArea.StandbyListLowPriority) != 0;
            _chkModifiedPage.IsChecked = (areas & MemoryArea.ModifiedPageList) != 0;
            _chkCombinedPage.IsChecked = (areas & MemoryArea.CombinedPageList) != 0;
            _chkSystemCache.IsChecked = (areas & MemoryArea.SystemFileCache) != 0;
            _chkModifiedFile.IsChecked = (areas & MemoryArea.ModifiedFileCache) != 0;
            _chkRegistryCache.IsChecked = (areas & MemoryArea.RegistryCache) != 0;

            _chkAutoClean.IsChecked = _settings.AutoCleanEnabled;
            _chkSafeAutoClean.IsChecked = _settings.SafeAutoCleanSsdMode;
            _txtInterval.Text = _settings.AutoCleanIntervalMinutes.ToString();
            _txtThreshold.Text = _settings.AutoCleanThresholdPercent.ToString();
            _txtExclusions.Text = _settings.ExcludedProcessesCsv;
            _chkNotifyAuto.IsChecked = _settings.NotifyOnAutoClean;
            _chkNotifyManual.IsChecked = _settings.NotifyOnManualClean;
            _chkUseToast.IsChecked = _settings.UseModernToast;
            _chkUseTrayBalloon.IsChecked = _settings.UseTrayBalloon;
            _chkAutoApplyStartup.IsChecked = _settings.AutoApplyThrottleStopOnStartup;
            SetTsInputs(_settings.LastPl1Watts, _settings.LastPl2Watts, _settings.LastSstMin, _settings.LastSstMax, _settings.LastTsEpp, _settings.LastSyncMmio, _settings.LastClampPl);
            _memoryEngine.SetExcludedProcesses(_settings.ExcludedProcessesCsv.Split(','));
        }

        private MemoryArea GetSelectedAreas()
        {
            MemoryArea areas = MemoryArea.None;
            if (_chkWorkingSet.IsChecked == true) areas |= MemoryArea.WorkingSet;
            if (_chkStandby.IsChecked == true) areas |= MemoryArea.StandbyList;
            if (_chkStandbyLow.IsChecked == true) areas |= MemoryArea.StandbyListLowPriority;
            if (_chkModifiedPage.IsChecked == true) areas |= MemoryArea.ModifiedPageList;
            if (_chkCombinedPage.IsChecked == true) areas |= MemoryArea.CombinedPageList;
            if (_chkSystemCache.IsChecked == true) areas |= MemoryArea.SystemFileCache;
            if (_chkModifiedFile.IsChecked == true) areas |= MemoryArea.ModifiedFileCache;
            if (_chkRegistryCache.IsChecked == true) areas |= MemoryArea.RegistryCache;
            return areas;
        }

        private void SaveUiToSettings()
        {
            _settings.SelectedMemoryAreas = (int)GetSelectedAreas();
            _settings.AutoCleanEnabled = _chkAutoClean.IsChecked == true;
            _settings.SafeAutoCleanSsdMode = _chkSafeAutoClean.IsChecked == true;
            _settings.AutoCleanIntervalMinutes = Math.Max(1, Math.Min(120, ParseInt(_txtInterval.Text, 5)));
            _settings.AutoCleanThresholdPercent = Math.Max(30, Math.Min(95, ParseInt(_txtThreshold.Text, 75)));
            _txtInterval.Text = _settings.AutoCleanIntervalMinutes.ToString();
            _txtThreshold.Text = _settings.AutoCleanThresholdPercent.ToString();
            _settings.ExcludedProcessesCsv = _txtExclusions.Text;
            _settings.NotifyOnAutoClean = _chkNotifyAuto.IsChecked == true;
            _settings.NotifyOnManualClean = _chkNotifyManual.IsChecked == true;
            _settings.UseModernToast = _chkUseToast.IsChecked == true;
            _settings.UseTrayBalloon = _chkUseTrayBalloon.IsChecked == true;
            _settings.AutoApplyThrottleStopOnStartup = _chkAutoApplyStartup.IsChecked == true;
            _memoryEngine.SetExcludedProcesses(_settings.ExcludedProcessesCsv.Split(','));
            _settings.Save();
        }

        private static int ParseInt(string s, int fallback)
        {
            int val;
            return int.TryParse(s, out val) ? val : fallback;
        }

        private void ShowCleanNotification(string trigger, double freedMb, uint beforePct, uint afterPct, double durationMs)
        {
            bool isAuto = trigger.IndexOf("Auto", StringComparison.OrdinalIgnoreCase) >= 0;
            bool isTest = trigger.IndexOf("Tes", StringComparison.OrdinalIgnoreCase) >= 0;

            if (!isTest)
            {
                if (isAuto && _chkNotifyAuto.IsChecked != true) return;
                if (!isAuto && _chkNotifyManual.IsChecked != true) return;
            }

            string title = isAuto ? "ATunnerCode • Auto-Clean Background" : "ATunnerCode • Pembersihan RAM";
            string mainMsg = string.Format("RAM dibebaskan {0:0.0} MB ({1}% -> {2}%)", freedMb, beforePct, afterPct);
            string meta = isAuto
                ? string.Format("Dipicu otomatis (ambang >= {0}%, jeda {1} mnt) • {2:0} ms",
                    ParseInt(_txtThreshold.Text, 75), ParseInt(_txtInterval.Text, 5), durationMs)
                : string.Format("Pemicu: {0} • Selesai dalam {1:0} ms", trigger, durationMs);

            if (_chkUseToast.IsChecked == true)
            {
                ShowToastNotification(title, mainMsg, meta, ModernTheme.AccentGreen);
            }
            else if (_chkUseTrayBalloon.IsChecked == true && _trayIcon != null)
            {
                NotificationHelper.PlayNotifySound();
                if (!NotificationHelper.IsUserInFullscreen())
                    _trayIcon.ShowBalloonTip(3500, title, mainMsg + Environment.NewLine + meta, WinForms.ToolTipIcon.Info);
            }
        }

        private void ShowToastNotification(string title, string mainMsg, string meta, SolidColorBrush accent)
        {
            NotificationHelper.PlayNotifySound();
            if (NotificationHelper.IsUserInFullscreen())
            {
                Log("Mode fullscreen terdeteksi: Toast disembunyikan, suara notifikasi diputar.");
                return;
            }
            var toast = new ToastWindow(title, mainMsg, meta, accent, delegate { ShowFromTray(); });
            toast.Show();
        }

        private void SetupTray()
        {
            var menu = new WinForms.ContextMenuStrip();
            menu.Items.Add("Buka ATunnerCode", null, delegate { ShowFromTray(); });
            menu.Items.Add("Bersihkan RAM Sekarang", null, delegate { RunMemoryCleanAsync("Tray"); });
            menu.Items.Add(new WinForms.ToolStripSeparator());
            menu.Items.Add("Mode: Hemat Baterai", null, delegate { ApplyPowerProfileAsync(T480sProfile.BatteryEco); });
            menu.Items.Add("Mode: Harian Seimbang", null, delegate { ApplyPowerProfileAsync(T480sProfile.BalancedDaily); });
            menu.Items.Add("Mode: Performa / Gaming", null, delegate { ApplyPowerProfileAsync(T480sProfile.PerformanceGaming); });
            menu.Items.Add("Mode: Overclock Sustained", null, delegate { ApplyPowerProfileAsync(T480sProfile.OverclockSustained); });
            menu.Items.Add(new WinForms.ToolStripSeparator());
            menu.Items.Add("Keluar", null, delegate
            {
                _isExiting = true;
                _trayIcon.Visible = false;
                Application.Current.Shutdown();
            });

            Drawing.Icon trayIco = null;
            try
            {
                trayIco = Drawing.Icon.ExtractAssociatedIcon(System.Reflection.Assembly.GetExecutingAssembly().Location);
            }
            catch { }

            _trayIcon = new WinForms.NotifyIcon
            {
                Icon = trayIco ?? Drawing.SystemIcons.Application,
                Text = "ATunnerCode",
                ContextMenuStrip = menu,
                Visible = true
            };
            _trayIcon.DoubleClick += delegate { ShowFromTray(); };
        }

        private void ShowFromTray()
        {
            Show();
            WindowState = WindowState.Normal;
            Activate();
        }

        protected override void OnClosing(CancelEventArgs e)
        {
            if (!_isExiting && _settings.MinimizeToTray)
            {
                e.Cancel = true;
                Hide();
                if (_trayIcon != null)
                    _trayIcon.ShowBalloonTip(2000, "ATunnerCode Berjalan di Background",
                        string.Format("Auto-Clean RAM aktif (Ambang >= {0}% tiap {1} menit).",
                            ParseInt(_txtThreshold.Text, 75), ParseInt(_txtInterval.Text, 5)),
                        WinForms.ToolTipIcon.Info);
                return;
            }
            if (_trayIcon != null) _trayIcon.Visible = false;
            base.OnClosing(e);
        }

        private void StartMonitor()
        {
            _monitorTimer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(1.5) };
            _monitorTimer.Tick += delegate { UpdateTelemetryAndAutoClean(); };
            _monitorTimer.Start();
            UpdateTelemetryAndAutoClean();
        }

        private void RefreshLivePowerStateAsync()
        {
            if (_isSyncingPower) return;
            _isSyncingPower = true;
            bool onAc = _cpuMonitor.Sample().IsOnAc;

            ThreadPool.QueueUserWorkItem(delegate
            {
                try
                {
                    var state = PowerTuner.DetectLiveState(onAc);
                    Dispatcher.BeginInvoke(new Action(delegate
                    {
                        _currentModeName = state.DetectedModeLabel;
                        _activeProfile = state.MatchedProfile;
                        _txtDashPowerBig.Text = state.DetectedModeLabel;
                        _txtDashPowerSub.Text = state.SummaryDetail;

                        SolidColorBrush accent = ModernTheme.AccentBlue;
                        if (state.MatchedProfile == T480sProfile.BatteryEco) accent = ModernTheme.AccentGreen;
                        else if (state.MatchedProfile == T480sProfile.PerformanceGaming) accent = ModernTheme.AccentAmber;
                        else if (state.MatchedProfile == T480sProfile.OverclockSustained) accent = ModernTheme.AccentRed;
                        _txtDashPowerBig.Foreground = accent;

                        foreach (var kv in _modeCards)
                        {
                            bool isMatch = state.MatchedProfile.HasValue && kv.Key == state.MatchedProfile.Value;
                            kv.Value.BorderBrush = isMatch ? accent : ModernTheme.BorderSubtle;
                            kv.Value.BorderThickness = isMatch ? new Thickness(1.6) : new Thickness(1);
                        }

                        if (!string.IsNullOrEmpty(_beforeCompareText))
                        {
                            _txtCpuCompareBadge.Text = string.Format("Sebelum: {0}  ->  Sesudah: {1} ({2:0.00} GHz)",
                                _beforeCompareText, _currentModeName, _latestCpuGhz);
                        }
                    }));
                }
                catch { }
                finally
                {
                    _isSyncingPower = false;
                }
            });
        }

        private void UpdateTelemetryAndAutoClean()
        {
            // 1. CPU Real-Time Telemetry & Chart
            var cpu = _cpuMonitor.Sample();
            _latestCpuGhz = cpu.CurrentGhz;
            _latestCpuLoad = cpu.LoadPercent;
            _healthEngine.RecordCpuSample(cpu.IsOnAc, _activeProfile, cpu.LoadPercent, cpu.CurrentGhz, cpu.TempCelsius);

            // AC <-> DC Auto-Switch for Battery Longevity
            if (_prevIsOnAc.HasValue && _prevIsOnAc.Value != cpu.IsOnAc && _chkAutoSwitchBattery != null && _chkAutoSwitchBattery.IsChecked == true && !_isBusy)
            {
                if (!cpu.IsOnAc)
                {
                    if (_activeProfile.HasValue && _activeProfile.Value != T480sProfile.BatteryEco)
                    {
                        _settings.LastAcProfile = _activeProfile.Value.ToString();
                        _settings.Save();
                    }
                    Log("Charger dicabut -> otomatis beralih ke Hemat Baterai untuk menjaga keawetan sel baterai.");
                    ApplyPowerProfileAsync(T480sProfile.BatteryEco);
                    if (_chkUseToast.IsChecked == true)
                        ShowToastNotification("ATunnerCode • Charger Dicabut", "Otomatis beralih ke Hemat Baterai", "Menjaga suhu & umur sel baterai.", ModernTheme.AccentGreen);
                }
                else
                {
                    T480sProfile acProf = T480sProfile.BalancedDaily;
                    try { acProf = (T480sProfile)Enum.Parse(typeof(T480sProfile), _settings.LastAcProfile ?? "BalancedDaily", true); }
                    catch { }
                    if (acProf != T480sProfile.BatteryEco)
                    {
                        Log("Charger terhubung -> kembali ke mode AC: " + acProf);
                        ApplyPowerProfileAsync(acProf);
                        if (_chkUseToast.IsChecked == true)
                            ShowToastNotification("ATunnerCode • Charger Terhubung", "Kembali ke mode " + acProf, "Daya AC aktif.", ModernTheme.AccentBlue);
                    }
                }
            }
            _prevIsOnAc = cpu.IsOnAc;

            // Screen Time 5-second Privacy-First Sampler
            if (_settings.ScreenTimeEnabled && (DateTime.Now - _lastScreenTimeSample).TotalSeconds >= 5.0)
            {
                int delta = (int)Math.Min(15, Math.Round((DateTime.Now - _lastScreenTimeSample).TotalSeconds));
                _lastScreenTimeSample = DateTime.Now;
                _screenTime.Sample(delta, cpu.IsOnAc);
                if (_activePageIndex == 6)
                    RefreshActivityUi();
            }

            // Smart Battery Care Alert (20%-80% longevity reminder)
            if (_settings.BatteryCareAlertEnabled && cpu.BatteryPercent > 0 && cpu.BatteryPercent <= 100 &&
                (DateTime.Now - _lastBatteryCareAlert).TotalMinutes >= 10)
            {
                if (cpu.IsOnAc && cpu.BatteryPercent >= _settings.BatteryCareStopPct)
                {
                    _lastBatteryCareAlert = DateTime.Now;
                    if (_chkUseToast.IsChecked == true)
                        ShowToastNotification("ATunnerCode • Battery Care",
                            string.Format("Baterai mencapai {0}% (Batas {1}%)", cpu.BatteryPercent, _settings.BatteryCareStopPct),
                            "Cabut charger atau gunakan Charge Threshold untuk menjaga umur sel.",
                            ModernTheme.AccentGreen);
                }
                else if (!cpu.IsOnAc && cpu.BatteryPercent <= _settings.BatteryCareStartPct)
                {
                    _lastBatteryCareAlert = DateTime.Now;
                    if (_chkUseToast.IsChecked == true)
                        ShowToastNotification("ATunnerCode • Battery Care",
                            string.Format("Baterai tersisa {0}%", cpu.BatteryPercent),
                            "Segera colok charger agar sel baterai tidak stres di bawah batas aman.",
                            ModernTheme.AccentAmber);
                }
            }

            _cpuGhzHistory.Add(cpu.CurrentGhz);
            _cpuLoadHistory.Add(cpu.LoadPercent);
            _cpuTempHistory.Add(cpu.TempCelsius.HasValue ? cpu.TempCelsius.Value : 0);
            if (_cpuGhzHistory.Count > MaxCpuSamples) _cpuGhzHistory.RemoveAt(0);
            if (_cpuLoadHistory.Count > MaxCpuSamples) _cpuLoadHistory.RemoveAt(0);
            if (_cpuTempHistory.Count > MaxCpuSamples) _cpuTempHistory.RemoveAt(0);

            string tempTxt = cpu.TempCelsius.HasValue ? string.Format("{0:0.0}°C", cpu.TempCelsius.Value) : "--°C";
            _txtCpuLiveStats.Text = string.Format("Frekuensi: {0:0.00} GHz  •  Load: {1:0}%  •  Suhu: {2}  •  Daya: {3:0.1}W ({4})  •  {5} ({6}%)",
                cpu.CurrentGhz, cpu.LoadPercent, tempTxt, cpu.PowerDrawWatts, cpu.PowerDrawSource, cpu.IsOnAc ? "AC" : "Baterai", cpu.BatteryPercent);

            if (_activeProfile.HasValue && _modeMeasuredLabels.ContainsKey(_activeProfile.Value))
            {
                _measuredProfileGhz[_activeProfile.Value] = cpu.CurrentGhz;
                _modeMeasuredLabels[_activeProfile.Value].Text = string.Format("Terukur saat aktif: {0:0.00} GHz ({1:0}% load)", cpu.CurrentGhz, cpu.LoadPercent);
                _modeMeasuredLabels[_activeProfile.Value].Foreground = ModernTheme.TextSecondary;
            }

            if (!string.IsNullOrEmpty(_beforeCompareText))
            {
                _txtCpuCompareBadge.Text = string.Format("Sebelum: {0}  ->  Sesudah: {1} ({2:0.00} GHz)",
                    _beforeCompareText, _currentModeName, _latestCpuGhz);
            }

            RedrawCpuChart();

            // 2. Periodically sync real Windows Power Plan state every 4.5s
            if ((DateTime.Now - _lastPowerSync).TotalSeconds >= 4.5)
            {
                _lastPowerSync = DateTime.Now;
                RefreshLivePowerStateAsync();
            }

            // 3. RAM Telemetry & Auto-Clean
            var snap = MemoryEngine.GetSnapshot();
            SolidColorBrush statusBrush = snap.LoadPercent >= 80
                ? ModernTheme.AccentRed
                : (snap.LoadPercent >= 60 ? ModernTheme.AccentAmber : ModernTheme.AccentGreen);

            _txtSideRamPct.Text = snap.LoadPercent + "%";
            _txtSideRamPct.Foreground = statusBrush;
            _txtSideRamDetail.Text = string.Format("{0:0.0} / {1:0.0} GB terpakai", snap.UsedGB, snap.TotalGB);
            _sideRamFill.Background = statusBrush;
            double trackW = _sideRamTrack.ActualWidth > 0 ? _sideRamTrack.ActualWidth : 200;
            _sideRamFill.Width = trackW * Math.Min(100, snap.LoadPercent) / 100.0;

            _txtDashRamBig.Text = string.Format("{0:0.0} / {1:0.0} GB", snap.UsedGB, snap.TotalGB);
            _txtDashRamBig.Foreground = statusBrush;
            _txtDashRamSub.Text = string.Format("{0}% terpakai • {1:0.0} GB bebas", snap.LoadPercent, snap.AvailableGB);
            _dashRamFill.Background = statusBrush;
            double dashTrackW = _dashRamTrack.ActualWidth > 0 ? _dashRamTrack.ActualWidth : 180;
            _dashRamFill.Width = dashTrackW * Math.Min(100, snap.LoadPercent) / 100.0;

            bool autoOn = _chkAutoClean.IsChecked == true;
            _txtDashAutoBig.Text = autoOn ? "Aktif (Background)" : "Nonaktif";
            _txtDashAutoBig.Foreground = autoOn ? ModernTheme.AccentGreen : ModernTheme.TextMuted;
            string lastInfo = _lastAutoClean == DateTime.MinValue
                ? "Belum berjalan"
                : string.Format("Terakhir {0:HH:mm} (-{1:0} MB)", _lastAutoClean, _lastFreedMb);
            _txtDashAutoSub.Text = autoOn
                ? string.Format(">= {0}% tiap {1} mnt • {2}", ParseInt(_txtThreshold.Text, 75), ParseInt(_txtInterval.Text, 5), lastInfo)
                : "Pembersihan manual saja";

            if (_trayIcon != null)
                _trayIcon.Text = string.Format("ATunnerCode | {0} | CPU {1:0.00} GHz | RAM {2}%", _currentModeName, cpu.CurrentGhz, snap.LoadPercent);

            if (autoOn && !_isBusy)
            {
                int thr = ParseInt(_txtThreshold.Text, 75);
                int interval = ParseInt(_txtInterval.Text, 5);
                TimeSpan sinceLast = DateTime.Now - _lastAutoClean;
                if (snap.LoadPercent >= (uint)thr && sinceLast.TotalMinutes >= interval)
                {
                    _lastAutoClean = DateTime.Now;
                    RunMemoryCleanAsync("Auto-Threshold");
                }
            }
        }

        private void RunMemoryCleanAsync(string trigger)
        {
            SaveUiToSettings();
            MemoryArea areas = GetSelectedAreas();
            if (areas == MemoryArea.None)
            {
                Log("Pilih minimal satu area memori di menu Pembersih RAM.");
                return;
            }

            // Safe Auto-Clean SSD Mode: skip WorkingSet in background auto-clean unless RAM >= 85%
            bool isAuto = trigger.IndexOf("Auto", StringComparison.OrdinalIgnoreCase) >= 0;
            if (isAuto && _chkSafeAutoClean.IsChecked == true)
            {
                var snapNow = MemoryEngine.GetSnapshot();
                if (snapNow.LoadPercent < 85 && (areas & MemoryArea.WorkingSet) != 0)
                {
                    areas &= ~MemoryArea.WorkingSet;
                    if (areas == MemoryArea.None) areas = MemoryArea.StandbyList | MemoryArea.ModifiedPageList;
                }
            }

            RunBackgroundTask("Memulai pembersihan RAM...", ModernTheme.AccentRed, delegate(Action<int, string> report)
            {
                var res = _memoryEngine.Optimize(areas, report);
                Dispatcher.BeginInvoke(new Action(delegate
                {
                    _lastAutoClean = DateTime.Now;
                    _lastFreedMb = res.FreedMB;
                    _txtLastCleanSummary.Text = string.Format("Terakhir dibersihkan: {0:HH:mm:ss} ({1}) — Bebas {2:0.0} MB ({3}% -> {4}%)",
                        _lastAutoClean, trigger, res.FreedMB, res.Before.LoadPercent, res.After.LoadPercent);
                    Log(string.Format("[{0}] Selesai {1:0}ms | RAM Dibebaskan: {2:0.0} MB ({3}% -> {4}%)",
                        trigger, res.Duration.TotalMilliseconds, res.FreedMB,
                        res.Before.LoadPercent, res.After.LoadPercent));
                    if (res.Errors.Count > 0)
                        Log("Catatan: " + string.Join("; ", res.Errors));

                    ShowCleanNotification(trigger, res.FreedMB, res.Before.LoadPercent, res.After.LoadPercent, res.Duration.TotalMilliseconds);
                }));
                return string.Format("Pembersihan RAM selesai — {0:0.0} MB dibebaskan ({1}% -> {2}%)",
                    res.FreedMB, res.Before.LoadPercent, res.After.LoadPercent);
            });
        }

        private void StartupThrottleStopCheckAsync()
        {
            if (!_throttleStop.IsAvailable)
            {
                string found = ThrottleStopHelper.FindThrottleStop();
                if (!string.IsNullOrEmpty(found))
                    _throttleStop.ExecutablePath = found;
            }

            if (_throttleStop.IsAvailable)
            {
                _txtTsPath.Text = _throttleStop.ExecutablePath;
                _settings.ThrottleStopPath = _throttleStop.ExecutablePath;
                _settings.Save();
                Log("ThrottleStop ditemukan: " + _throttleStop.ExecutablePath);

                if (_settings.AutoApplyThrottleStopOnStartup)
                {
                    T480sProfile prof = T480sProfile.BalancedDaily;
                    try { prof = (T480sProfile)Enum.Parse(typeof(T480sProfile), _settings.LastProfile ?? "BalancedDaily", true); }
                    catch { }
                    ApplyPowerProfileAsync(prof);
                }
            }
            else
            {
                Log("ThrottleStop.exe belum ditemukan di laptop ini.");
                var res = MessageBox.Show(
                    "ThrottleStop.exe tidak ditemukan di laptop ini.\n\nATunnerCode membutuhkan ThrottleStop untuk mengatur TDP PL1/PL2 & SpeedShift EPP hardware. Apakah Anda ingin mengunduh ThrottleStop secara otomatis sekarang?",
                    "ATunnerCode — ThrottleStop Tidak Ditemukan",
                    MessageBoxButton.YesNo,
                    MessageBoxImage.Question);
                if (res == MessageBoxResult.Yes)
                    DownloadThrottleStopAsync(true);
            }
        }

        private void DownloadThrottleStopAsync(bool applyPresetAfter)
        {
            RunBackgroundTask("Mengunduh ThrottleStop...", ModernTheme.AccentBlue, delegate(Action<int, string> report)
            {
                string msg;
                bool ok = _throttleStop.TryDownloadAndExtract(report, out msg);
                Dispatcher.BeginInvoke(new Action(delegate
                {
                    Log(msg);
                    if (ok)
                    {
                        _txtTsPath.Text = _throttleStop.ExecutablePath;
                        _settings.ThrottleStopPath = _throttleStop.ExecutablePath;
                        _settings.Save();
                    }
                    else
                    {
                        ThrottleStopHelper.OpenOfficialDownloadPage();
                        MessageBox.Show(msg, "ATunnerCode — Download ThrottleStop", MessageBoxButton.OK, MessageBoxImage.Information);
                    }
                }));

                if (ok && applyPresetAfter)
                {
                    report(85, "Menerapkan preset awal ke ThrottleStop...");
                    T480sProfile prof = T480sProfile.BalancedDaily;
                    try { prof = (T480sProfile)Enum.Parse(typeof(T480sProfile), _settings.LastProfile ?? "BalancedDaily", true); }
                    catch { }
                    int pl1, pl2, sstMin, sstMax, tsEpp;
                    PowerTuner.GetAdaptivePresetSpecs(_hardware, prof, _settings.ThermalCeilingWatts, out pl1, out pl2, out sstMin, out sstMax, out tsEpp);
                    _powerTuner.ApplyProfile(prof);
                    _throttleStop.WriteT480sConfig(pl1, pl2, sstMin, sstMax, tsEpp, true, false);
                    _throttleStop.LaunchOrRestart();
                }

                return ok ? "ThrottleStop siap & preset diterapkan!" : "Halaman download resmi dibuka di browser.";
            });
        }

        private void RunThermalCalibrationAsync()
        {
            RunBackgroundTask("Menjalankan Kalibrasi Pendingin (15 Detik)...", ModernTheme.AccentGreen, delegate(Action<int, string> report)
            {
                var mon = new CpuMonitor();
                mon.Sample();
                int baseTdp = _hardware.BaselineTdpWatts;
                int[] stages = new[] { baseTdp, (int)Math.Round(baseTdp * 1.35), (int)Math.Round(baseTdp * 1.65) };
                int bestStable = baseTdp;

                for (int s = 0; s < stages.Length; s++)
                {
                    int w = stages[s];
                    report(15 + s * 28, string.Format("Menguji stabilitas clock pada beban {0}W (Tahap {1}/3)...", w, s + 1));

                    if (_throttleStop.IsAvailable)
                    {
                        _throttleStop.WriteT480sConfig(w, (int)Math.Round(w * 1.4), 1, _hardware.MaxTurboMultiplier, 0, true, false);
                        _throttleStop.LaunchOrRestart();
                    }

                    // Brief multi-core math workload (~4s per stage)
                    bool stopFlag = false;
                    var workers = new List<Thread>();
                    for (int t = 0; t < Math.Max(2, Environment.ProcessorCount / 2); t++)
                    {
                        var th = new Thread(new ThreadStart(delegate
                        {
                            double x = 1.0001;
                            while (!stopFlag) { x = Math.Sqrt(x * 1.00001 + 1.0); if (x > 1e9) x = 1.0001; }
                        })) { IsBackground = true };
                        th.Start();
                        workers.Add(th);
                    }

                    int throttleDrops = 0;
                    for (int k = 0; k < 4; k++)
                    {
                        Thread.Sleep(950);
                        var sample = mon.Sample();
                        if (sample.LoadPercent >= 45 && sample.CurrentGhz < (_hardware.MaxClockMhz / 1000.0) * 0.90)
                            throttleDrops++;
                    }
                    stopFlag = true;
                    foreach (var th in workers) { try { th.Join(300); } catch { } }

                    if (throttleDrops <= 1)
                        bestStable = w;
                    else
                        break;
                }

                _settings.ThermalCeilingWatts = bestStable;
                _settings.Save();

                Dispatcher.BeginInvoke(new Action(delegate
                {
                    Log(string.Format("[Kalibrasi Pendingin] Selesai! Batas ThermalCeiling optimal terdeteksi: {0}W (disimpan untuk menyesuaikan preset).", bestStable));
                }));
                return string.Format("Kalibrasi selesai — ThermalCeiling optimal: {0}W!", bestStable);
            });
        }

        private void OpenPresetEditor(T480sProfile profile, string title)
        {
            int pl1, pl2, sstMin, sstMax, tsEpp, winEpp;
            PowerTuner.GetEffectivePresetSpecs(_hardware, profile, _settings, out pl1, out pl2, out sstMin, out sstMax, out tsEpp, out winEpp);

            var dlg = new PresetEditorWindow(title, pl1, pl2, sstMin, sstMax, tsEpp, winEpp) { Owner = this };
            if (dlg.ShowDialog() == true)
            {
                if (dlg.ResetRequested)
                {
                    _settings.CustomPresets.Remove(profile.ToString());
                    Log(string.Format("Preset [{0}] dikembalikan ke default chipset.", title));
                }
                else if (dlg.ResultOverride != null)
                {
                    _settings.CustomPresets[profile.ToString()] = dlg.ResultOverride;
                    Log(string.Format("Preset [{0}] disimpan: PL1={1}W, PL2={2}W, SST={3}-{4}x, TS_EPP={5}, WinEPP={6}%.",
                        title, dlg.ResultOverride.Pl1Watts, dlg.ResultOverride.Pl2Watts,
                        dlg.ResultOverride.SstMin, dlg.ResultOverride.SstMax,
                        dlg.ResultOverride.TsEpp, dlg.ResultOverride.WinEpp));
                }
                _settings.Save();

                int n1, n2, nMin, nMax, nTs, nWin;
                bool isCust = PowerTuner.GetEffectivePresetSpecs(_hardware, profile, _settings, out n1, out n2, out nMin, out nMax, out nTs, out nWin);
                if (_modeTagLabels.ContainsKey(profile))
                    _modeTagLabels[profile].Text = string.Format("{0}{1}W/{2}W", isCust ? "Custom " : "", n1, n2);
                if (_modeApplyButtons.ContainsKey(profile))
                    _modeApplyButtons[profile].Content = string.Format("Terapkan ({0}W/{1}W)", n1, n2);
            }
        }

        private void ApplyPowerProfileAsync(T480sProfile profile)
        {
            _beforeCompareText = string.Format("{0} ({1:0.00} GHz)", _currentModeName, _latestCpuGhz);

            int pl1, pl2, sstMin, sstMax, tsEpp, winEpp;
            PowerTuner.GetEffectivePresetSpecs(_hardware, profile, _settings, out pl1, out pl2, out sstMin, out sstMax, out tsEpp, out winEpp);
            PresetOverride ov = null;
            if (_settings.CustomPresets != null)
                _settings.CustomPresets.TryGetValue(profile.ToString(), out ov);

            _settings.LastProfile = profile.ToString();
            if (profile != T480sProfile.BatteryEco)
                _settings.LastAcProfile = profile.ToString();
            _settings.LastPl1Watts = pl1;
            _settings.LastPl2Watts = pl2;
            _settings.LastSstMin = sstMin;
            _settings.LastSstMax = sstMax;
            _settings.LastTsEpp = tsEpp;
            _settings.Save();

            SolidColorBrush accent = profile == T480sProfile.BatteryEco
                ? ModernTheme.AccentGreen
                : (profile == T480sProfile.BalancedDaily ? ModernTheme.AccentBlue : ModernTheme.AccentRed);

            RunBackgroundTask("Menyiapkan profil performa + TDP ATunnerCode...", accent, delegate(Action<int, string> report)
            {
                report(25, "Mengatur Turbo Boost & SpeedShift EPP Windows...");
                Thread.Sleep(140);
                report(55, "Mengatur Intel UHD 620, PCIe ASPM & Cooling Policy...");
                var logs = _powerTuner.ApplyProfile(profile, ov);

                if (_throttleStop.IsAvailable)
                {
                    report(82, string.Format("Menerapkan ThrottleStop PL1 {0}W / PL2 {1}W & EPP {2}...", pl1, pl2, tsEpp));
                    string m1 = _throttleStop.WriteT480sConfig(pl1, pl2, sstMin, sstMax, tsEpp, true, false);
                    string m2 = _throttleStop.LaunchOrRestart();
                    logs.Add(m1);
                    logs.Add(m2);
                }
                else
                {
                    logs.Add("Info: ThrottleStop.exe belum dipilih, hanya profil Windows Power Plan yang diterapkan.");
                    Thread.Sleep(140);
                }

                Dispatcher.BeginInvoke(new Action(delegate
                {
                    SetTsInputs(pl1, pl2, sstMin, sstMax, tsEpp, true, false);
                    foreach (var line in logs) Log(line);
                }));
                return string.Format("Profil [{0}] aktif (PL1 {1}W / PL2 {2}W, EPP {3})!", profile, pl1, pl2, tsEpp);
            }, delegate
            {
                _lastPowerSync = DateTime.MinValue;
                RefreshLivePowerStateAsync();
            });
        }

        private void RunQuickOptimizeAsync()
        {
            SaveUiToSettings();
            _beforeCompareText = string.Format("{0} ({1:0.00} GHz)", _currentModeName, _latestCpuGhz);
            MemoryArea areas = GetSelectedAreas();
            if (areas == MemoryArea.None)
                areas = MemoryArea.WorkingSet | MemoryArea.StandbyList | MemoryArea.ModifiedPageList | MemoryArea.CombinedPageList;

            int pl1, pl2, sstMin, sstMax, tsEpp;
            PowerTuner.GetAdaptivePresetSpecs(_hardware, T480sProfile.BalancedDaily, _settings.ThermalCeilingWatts, out pl1, out pl2, out sstMin, out sstMax, out tsEpp);

            RunBackgroundTask("Menjalankan Optimasi Instan 1-Klik...", ModernTheme.AccentRed, delegate(Action<int, string> report)
            {
                var res = _memoryEngine.Optimize(areas, delegate(int pct, string msg)
                {
                    report((int)(pct * 0.60), msg);
                });
                report(75, "Mengaktifkan Mode Harian Seimbang (Windows & UHD 620)...");
                var pLogs = _powerTuner.ApplyProfile(T480sProfile.BalancedDaily);

                if (_throttleStop.IsAvailable)
                {
                    report(90, string.Format("Menyetel TDP ThrottleStop PL1 {0}W / PL2 {1}W...", pl1, pl2));
                    pLogs.Add(_throttleStop.WriteT480sConfig(pl1, pl2, sstMin, sstMax, tsEpp, true, false));
                    pLogs.Add(_throttleStop.LaunchOrRestart());
                }

                Dispatcher.BeginInvoke(new Action(delegate
                {
                    SetTsInputs(pl1, pl2, sstMin, sstMax, tsEpp, true, false);
                    _lastAutoClean = DateTime.Now;
                    _lastFreedMb = res.FreedMB;
                    _txtLastCleanSummary.Text = string.Format("Terakhir dibersihkan: {0:HH:mm:ss} (Optimasi Cepat) — Bebas {1:0.0} MB",
                        _lastAutoClean, res.FreedMB);
                    Log(string.Format("[Optimasi Cepat] RAM Dibebaskan: {0:0.0} MB ({1}% -> {2}%)",
                        res.FreedMB, res.Before.LoadPercent, res.After.LoadPercent));
                    foreach (var line in pLogs) Log(line);
                    ShowCleanNotification("Optimasi Cepat", res.FreedMB, res.Before.LoadPercent, res.After.LoadPercent, res.Duration.TotalMilliseconds);
                }));
                return string.Format("Optimasi selesai — {0:0.0} MB dibebaskan & Mode Seimbang aktif!", res.FreedMB);
            }, delegate
            {
                _lastPowerSync = DateTime.MinValue;
                RefreshLivePowerStateAsync();
            });
        }

        private UIElement BuildTourOverlay()
        {
            _tourOverlay = new Grid { Visibility = Visibility.Collapsed };

            _tourBackdrop = new Path
            {
                Fill = new SolidColorBrush(Color.FromArgb(196, 4, 5, 8)),
                IsHitTestVisible = true
            };
            _tourOverlay.Children.Add(_tourBackdrop);

            _tourCanvas = new Canvas { ClipToBounds = true };

            _tourHighlightRing = new Border
            {
                BorderBrush = ModernTheme.AccentVolt,
                BorderThickness = new Thickness(2),
                CornerRadius = new CornerRadius(10),
                IsHitTestVisible = false
            };
            _tourCanvas.Children.Add(_tourHighlightRing);

            _tourCard = new Border
            {
                Width = 370,
                Background = ModernTheme.BgCardElevated,
                BorderBrush = ModernTheme.AccentVolt,
                BorderThickness = new Thickness(1.5),
                CornerRadius = new CornerRadius(12),
                Padding = new Thickness(16)
            };

            var st = new StackPanel();
            _txtTourStep = new TextBlock
            {
                Text = "PANDUAN PEMULA • 1 / 5",
                FontSize = 10.5,
                FontWeight = FontWeights.Bold,
                Foreground = ModernTheme.AccentVolt,
                Margin = new Thickness(0, 0, 0, 4)
            };
            _txtTourTitle = new TextBlock
            {
                Text = "",
                FontSize = 15,
                FontWeight = FontWeights.Bold,
                Foreground = ModernTheme.TextPrimary,
                TextWrapping = TextWrapping.Wrap,
                Margin = new Thickness(0, 0, 0, 6)
            };
            _txtTourBody = new TextBlock
            {
                Text = "",
                FontSize = 12,
                Foreground = ModernTheme.TextSecondary,
                TextWrapping = TextWrapping.Wrap,
                LineHeight = 17.5,
                Margin = new Thickness(0, 0, 0, 14)
            };

            var btnRow = new Grid();
            var btnSkip = CreateButton("Lewati", ModernTheme.BgCard, ModernTheme.BorderSubtle);
            btnSkip.Padding = new Thickness(10, 5, 10, 5);
            btnSkip.FontSize = 11.5;
            btnSkip.HorizontalAlignment = HorizontalAlignment.Left;
            btnSkip.Click += delegate { FinishTour(); };
            btnRow.Children.Add(btnSkip);

            var rightBtns = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right };
            _btnTourPrev = CreateButton("Kembali", ModernTheme.BgCard, ModernTheme.BorderHover);
            _btnTourPrev.Padding = new Thickness(10, 5, 10, 5);
            _btnTourPrev.FontSize = 11.5;
            _btnTourPrev.Margin = new Thickness(0, 0, 8, 0);
            _btnTourPrev.Click += delegate
            {
                if (_tourStepIndex > 0) StartTour(_tourStepIndex - 1);
            };
            rightBtns.Children.Add(_btnTourPrev);

            _btnTourNext = CreateButton("Lanjut", ModernTheme.AccentVolt, ModernTheme.AccentVolt);
            _btnTourNext.Padding = new Thickness(14, 5, 14, 5);
            _btnTourNext.FontSize = 11.5;
            _btnTourNext.Click += delegate
            {
                if (_tourStepIndex < 4) StartTour(_tourStepIndex + 1);
                else FinishTour();
            };
            rightBtns.Children.Add(_btnTourNext);
            btnRow.Children.Add(rightBtns);

            st.Children.Add(_txtTourStep);
            st.Children.Add(_txtTourTitle);
            st.Children.Add(_txtTourBody);
            st.Children.Add(btnRow);
            _tourCard.Child = st;
            _tourCanvas.Children.Add(_tourCard);

            _tourOverlay.Children.Add(_tourCanvas);
            return _tourOverlay;
        }

        private void StartTour(int step)
        {
            _tourStepIndex = Math.Max(0, Math.Min(4, step));
            SwitchPage(0);
            _tourOverlay.Visibility = Visibility.Visible;
            Dispatcher.BeginInvoke(new Action(delegate { PositionTourStep(_tourStepIndex); }),
                System.Windows.Threading.DispatcherPriority.Render);
        }

        private void PositionTourStep(int step)
        {
            if (_windowLayerHost == null || _windowLayerHost.ActualWidth <= 0 || _windowLayerHost.ActualHeight <= 0)
                return;

            string[] titles = new string[]
            {
                "Pantau CPU & Suhu Secara Langsung",
                "Pilih Mode Sesuai Aktivitas Anda",
                "Auto-Setup Aman (1-Klik Pemula)",
                "Bersihkan RAM Tanpa Menutup Aplikasi",
                "Cek Umur Laptop, Repasta & Gemini AI"
            };
            string[] bodies = new string[]
            {
                "Grafik ini menunjukkan beban CPU (%), kecepatan prosesor (GHz), dan suhu (°C). Jika laptop terasa panas atau kecepatan turun terus, Anda langsung mengetahuinya di sini.",
                "Tidak perlu paham angka Watt! Pilih 'Hemat Baterai' untuk ngetik/kuliah, 'Harian Seimbang' untuk kerja & coding, atau 'Performa / Gaming' saat main game & edit video.",
                "Baru pertama kali pakai? Klik tombol ini agar ATunnerCode otomatis mengatur mode Seimbang, Auto-Clean RAM aman SSD, pengingat baterai 25%–80%, dan Screen Time lokal.",
                "Laptop mulai patah-patah karena banyak tab? Klik 'Bersihkan RAM' kapan saja untuk membuang sampah memori tanpa menutup kerjaan yang sedang terbuka.",
                "Buka menu Perisai (Kesehatan) untuk cek apakah laptop waktunya bersih debu/repasta, atau buka menu Grafik (Activity & AI) agar Gemini AI pilihkan mode terbaik!"
            };

            FrameworkElement[] targets = new FrameworkElement[]
            {
                _tourCpuCard,
                _tourModeGrid,
                _tourBtnAutoSetup,
                _tourBtnTopClean,
                _navItems.Count > 5 ? (FrameworkElement)_navItems[5] : _tourBtnTopClean
            };

            _txtTourStep.Text = string.Format("PANDUAN PEMULA • {0} / 5", step + 1);
            _txtTourTitle.Text = titles[step];
            _txtTourBody.Text = bodies[step];
            _btnTourPrev.Visibility = step > 0 ? Visibility.Visible : Visibility.Collapsed;
            _btnTourNext.Content = step == 4 ? "Selesai" : "Lanjut";

            FrameworkElement target = targets[step];
            double w = _windowLayerHost.ActualWidth;
            double h = _windowLayerHost.ActualHeight;

            Rect hole = new Rect(w / 2 - 150, h / 2 - 60, 300, 120);
            if (target != null && target.IsVisible && target.ActualWidth > 0 && target.ActualHeight > 0)
            {
                Point pt = target.TransformToVisual(_windowLayerHost).Transform(new Point(0, 0));
                double pad = 6;
                hole = new Rect(
                    Math.Max(4, pt.X - pad),
                    Math.Max(4, pt.Y - pad),
                    Math.Min(w - 8, target.ActualWidth + pad * 2),
                    Math.Min(h - 8, target.ActualHeight + pad * 2));
            }

            var fullRect = new RectangleGeometry(new Rect(0, 0, w, h));
            var holeRect = new RectangleGeometry(hole, 10, 10);
            _tourBackdrop.Data = new CombinedGeometry(GeometryCombineMode.Exclude, fullRect, holeRect);

            _tourHighlightRing.Width = hole.Width;
            _tourHighlightRing.Height = hole.Height;
            Canvas.SetLeft(_tourHighlightRing, hole.Left);
            Canvas.SetTop(_tourHighlightRing, hole.Top);

            _tourCard.Measure(new Size(370, 400));
            double cardW = 370;
            double cardH = _tourCard.DesiredSize.Height > 0 ? _tourCard.DesiredSize.Height : 185;

            double cardLeft = hole.Left;
            if (cardLeft + cardW > w - 20) cardLeft = w - cardW - 20;
            if (cardLeft < 20) cardLeft = 20;

            double cardTop = hole.Bottom + 14;
            if (cardTop + cardH > h - 20)
                cardTop = Math.Max(20, hole.Top - cardH - 14);

            Canvas.SetLeft(_tourCard, cardLeft);
            Canvas.SetTop(_tourCard, cardTop);
        }

        private void FinishTour()
        {
            _tourOverlay.Visibility = Visibility.Collapsed;
            if (!_settings.HasCompletedTour)
            {
                _settings.HasCompletedTour = true;
                _settings.Save();
            }
            Log("Panduan pemula selesai. Klik '? Panduan' di bar atas kapan saja untuk mengulang.");
        }

        private void RunSafeAutoSetup()
        {
            _settings.AutoCleanEnabled = true;
            _settings.AutoCleanIntervalMinutes = 5;
            _settings.AutoCleanThresholdPercent = 75;
            _settings.SafeAutoCleanSsdMode = true;
            _settings.NotifyOnAutoClean = true;
            _settings.NotifyOnManualClean = true;
            _settings.UseModernToast = true;
            _settings.UseTrayBalloon = false;
            _settings.AutoSwitchOnBattery = true;
            _settings.BatteryCareAlertEnabled = true;
            _settings.BatteryCareStartPct = 25;
            _settings.BatteryCareStopPct = 80;
            _settings.ScreenTimeEnabled = true;
            _settings.Save();

            LoadSettingsToUi();
            ApplyPowerProfileAsync(T480sProfile.BalancedDaily);

            string summary = "Mode Harian Seimbang + Auto-Clean RAM aman SSD (75%) + Battery Care 25%–80% + Screen Time lokal diaktifkan.";
            Log("[Auto-Setup Aman] " + summary);
            ShowToastNotification("ATunnerCode • Auto-Setup Aman Selesai", "Laptop Siap untuk Kerja & Gaming Ringan", summary, ModernTheme.AccentGreen);
        }

        private void Log(string message)
        {
            string line = string.Format("[{0:HH:mm:ss}] {1}", DateTime.Now, message);
            if (_txtLogLatest != null)
                _txtLogLatest.Text = line;
            if (_txtLog != null)
            {
                _txtLog.AppendText(line + Environment.NewLine);
                _txtLog.ScrollToEnd();
            }
        }
    }
}
