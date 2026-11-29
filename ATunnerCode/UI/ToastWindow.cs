using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Threading;

namespace T480sTuner.UI
{
    public class ToastWindow : Window
    {
        private readonly DispatcherTimer _closeTimer;

        public ToastWindow(string title, string message, string metaLine, SolidColorBrush accent, Action onOpenApp)
        {
            WindowStyle = WindowStyle.None;
            AllowsTransparency = true;
            Background = Brushes.Transparent;
            Topmost = true;
            ShowInTaskbar = false;
            ShowActivated = false;
            ResizeMode = ResizeMode.NoResize;
            SizeToContent = SizeToContent.WidthAndHeight;
            Opacity = 0;

            var card = new Border
            {
                Width = 372,
                Background = ModernTheme.BrushFromHex("#171B22"),
                BorderBrush = ModernTheme.BrushFromHex("#333C4D"),
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(10),
                Padding = new Thickness(14, 12, 14, 12),
                Cursor = Cursors.Hand,
                Margin = new Thickness(8)
            };

            var grid = new Grid();
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(36) });
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var logo = (FrameworkElement)UiIcons.CreateBrandLogo(28);
            logo.VerticalAlignment = VerticalAlignment.Top;
            logo.Margin = new Thickness(0, 2, 0, 0);
            Grid.SetColumn(logo, 0);

            var body = new StackPanel { Margin = new Thickness(6, 0, 8, 0) };
            body.Children.Add(new TextBlock
            {
                Text = title,
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 12.5,
                FontWeight = FontWeights.Bold,
                Foreground = ModernTheme.TextPrimary,
                TextWrapping = TextWrapping.Wrap
            });
            body.Children.Add(new TextBlock
            {
                Text = message,
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 12,
                Foreground = accent,
                FontWeight = FontWeights.SemiBold,
                TextWrapping = TextWrapping.Wrap,
                Margin = new Thickness(0, 3, 0, 0)
            });
            if (!string.IsNullOrEmpty(metaLine))
            {
                body.Children.Add(new TextBlock
                {
                    Text = metaLine,
                    FontFamily = new FontFamily("Segoe UI"),
                    FontSize = 11,
                    Foreground = ModernTheme.TextSecondary,
                    TextWrapping = TextWrapping.Wrap,
                    Margin = new Thickness(0, 3, 0, 0)
                });
            }
            Grid.SetColumn(body, 1);

            var closeBtn = new TextBlock
            {
                Text = "✕",
                FontSize = 11,
                Foreground = ModernTheme.TextMuted,
                VerticalAlignment = VerticalAlignment.Top,
                Padding = new Thickness(4, 0, 0, 4),
                Cursor = Cursors.Hand
            };
            closeBtn.MouseLeftButtonUp += delegate(object s, MouseButtonEventArgs e)
            {
                e.Handled = true;
                FadeOutAndClose();
            };
            Grid.SetColumn(closeBtn, 2);

            grid.Children.Add(logo);
            grid.Children.Add(body);
            grid.Children.Add(closeBtn);
            card.Child = grid;

            card.MouseLeftButtonUp += delegate
            {
                if (onOpenApp != null) onOpenApp();
                FadeOutAndClose();
            };

            Content = card;

            Loaded += delegate
            {
                Rect area = SystemParameters.WorkArea;
                Left = area.Right - ActualWidth - 10;
                Top = area.Bottom - ActualHeight - 10;

                var fadeIn = new DoubleAnimation(0, 1, TimeSpan.FromMilliseconds(220))
                {
                    EasingFunction = new CubicEase { EasingMode = EasingMode.EaseOut }
                };
                BeginAnimation(OpacityProperty, fadeIn);
            };

            _closeTimer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(4.5) };
            _closeTimer.Tick += delegate
            {
                _closeTimer.Stop();
                FadeOutAndClose();
            };
            _closeTimer.Start();
        }

        private void FadeOutAndClose()
        {
            if (_closeTimer != null) _closeTimer.Stop();
            var fadeOut = new DoubleAnimation(Opacity, 0, TimeSpan.FromMilliseconds(220));
            fadeOut.Completed += delegate { Close(); };
            BeginAnimation(OpacityProperty, fadeOut);
        }
    }
}
