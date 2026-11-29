using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Shapes;

namespace T480sTuner.UI
{
    public static class UiIcons
    {
        public static UIElement CreateBrandLogo(double size)
        {
            var grid = new Grid { Width = size, Height = size };

            var bg = new Border
            {
                CornerRadius = new CornerRadius(size * 0.24),
                BorderThickness = new Thickness(1.2),
                BorderBrush = new SolidColorBrush(Color.FromRgb(64, 72, 86)),
                Background = new LinearGradientBrush(
                    Color.FromRgb(38, 43, 52),
                    Color.FromRgb(20, 23, 29),
                    45)
            };
            grid.Children.Add(bg);

            var canvas = new Canvas { Width = size, Height = size };

            // Blue Intel performance arc
            var blueArc = new Path
            {
                Stroke = new SolidColorBrush(Color.FromRgb(0, 145, 255)),
                StrokeThickness = 3.0,
                StrokeStartLineCap = PenLineCap.Round,
                StrokeEndLineCap = PenLineCap.Round,
                Data = Geometry.Parse("M 10,30 A 14,14 0 1 1 26,8")
            };

            // Red ThinkPad accent arc
            var redArc = new Path
            {
                Stroke = new SolidColorBrush(Color.FromRgb(226, 35, 26)),
                StrokeThickness = 3.0,
                StrokeStartLineCap = PenLineCap.Round,
                StrokeEndLineCap = PenLineCap.Round,
                Data = Geometry.Parse("M 30,11 A 14,14 0 0 1 32,30")
            };

            // Center TrackPoint dot
            var dot = new Ellipse
            {
                Width = 11,
                Height = 11,
                Fill = new SolidColorBrush(Color.FromRgb(226, 35, 26))
            };
            Canvas.SetLeft(dot, (size - 11) / 2.0);
            Canvas.SetTop(dot, (size - 11) / 2.0);

            canvas.Children.Add(blueArc);
            canvas.Children.Add(redArc);
            canvas.Children.Add(dot);

            if (Math.Abs(size - 42) > 0.5)
            {
                canvas.LayoutTransform = new ScaleTransform(size / 42.0, size / 42.0);
            }

            grid.Children.Add(canvas);
            return grid;
        }

        public static Path CreateIcon(string pathData, Brush stroke, double size = 16)
        {
            return new Path
            {
                Width = size,
                Height = size,
                Stretch = Stretch.Uniform,
                Stroke = stroke,
                StrokeThickness = 1.75,
                StrokeStartLineCap = PenLineCap.Round,
                StrokeEndLineCap = PenLineCap.Round,
                StrokeLineJoin = PenLineJoin.Round,
                Data = Geometry.Parse(pathData),
                SnapsToDevicePixels = true
            };
        }

        // Consistent 24x24 Lucide-style stroke icons
        public const string Dashboard = "M3,3 H10 V10 H3 Z M14,3 H21 V10 H14 Z M3,14 H10 V21 H3 Z M14,14 H21 V21 H14 Z";
        public const string Memory = "M6,6 H18 V18 H6 Z M9,2 V6 M15,2 V6 M9,18 V22 M15,18 V22 M2,9 H6 M2,15 H6 M18,9 H22 M18,15 H22";
        public const string Cpu = "M4,4 H20 V20 H4 Z M9,9 H15 V15 H9 Z M9,1 V4 M15,1 V4 M9,20 V23 M15,20 V23 M20,9 H23 M20,15 H23 M1,9 H4 M1,15 H4";
        public const string Bolt = "M13,2 L3,14 H12 L11,22 L21,10 H12 Z";
        public const string Sliders = "M4,21 V14 M4,10 V3 M12,21 V12 M12,8 V3 M20,21 V16 M20,12 V3 M1,14 H7 M9,8 H15 M17,16 H23";
        public const string Battery = "M2,7 H18 V17 H2 Z M22,11 V13 M6,10 V14 M10,10 V14";
        public const string Balance = "M12,3 V21 M3,7 L12,3 L21,7 M6,7 L3,14 A3,3 0 0 0 9,14 Z M18,7 L15,14 A3,3 0 0 0 21,14 Z";
        public const string Spark = "M12,2 L14.5,9.5 L22,12 L14.5,14.5 L12,22 L9.5,14.5 L2,12 L9.5,9.5 Z";
        public const string Info = "M12,2 A10,10 0 1 1 11.99,2 Z M12,16 V12 M12,8 H12.01";
        public const string Shield = "M12,2 L20,5 V11 C20,16.5 16.5,20.5 12,22 C7.5,20.5 4,16.5 4,11 V5 Z M9,12 L11,14 L15,10";
        public const string Activity = "M22,12 H18 L15,21 L9,3 L6,12 H2";
    }
}
