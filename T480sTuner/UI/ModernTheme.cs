using System;
using System.Windows;
using System.Windows.Markup;
using System.Windows.Media;

namespace T480sTuner.UI
{
    public static class ModernTheme
    {
        public static readonly SolidColorBrush BgCanvas = BrushFromHex("#0F1115");
        public static readonly SolidColorBrush BgSidebar = BrushFromHex("#15181E");
        public static readonly SolidColorBrush BgCard = BrushFromHex("#1B1F27");
        public static readonly SolidColorBrush BgCardElevated = BrushFromHex("#232833");
        public static readonly SolidColorBrush BgInput = BrushFromHex("#12151B");
        public static readonly SolidColorBrush BorderSubtle = BrushFromHex("#282E3A");
        public static readonly SolidColorBrush BorderHover = BrushFromHex("#3B4456");
        public static readonly SolidColorBrush TextPrimary = BrushFromHex("#F1F5F9");
        public static readonly SolidColorBrush TextSecondary = BrushFromHex("#94A3B8");
        public static readonly SolidColorBrush TextMuted = BrushFromHex("#64748B");

        public static readonly SolidColorBrush AccentRed = BrushFromHex("#E2231A");
        public static readonly SolidColorBrush AccentBlue = BrushFromHex("#0084EB");
        public static readonly SolidColorBrush AccentGreen = BrushFromHex("#22C55E");
        public static readonly SolidColorBrush AccentAmber = BrushFromHex("#F59E0B");

        static ModernTheme()
        {
            BgCanvas.Freeze(); BgSidebar.Freeze(); BgCard.Freeze(); BgCardElevated.Freeze();
            BgInput.Freeze(); BorderSubtle.Freeze(); BorderHover.Freeze();
            TextPrimary.Freeze(); TextSecondary.Freeze(); TextMuted.Freeze();
            AccentRed.Freeze(); AccentBlue.Freeze(); AccentGreen.Freeze(); AccentAmber.Freeze();
        }

        public static SolidColorBrush BrushFromHex(string hex)
        {
            return (SolidColorBrush)new BrushConverter().ConvertFromString(hex);
        }

        public static ResourceDictionary CreateResources()
        {
            const string xaml = @"
<ResourceDictionary xmlns=""http://schemas.microsoft.com/winfx/2006/xaml/presentation""
                    xmlns:x=""http://schemas.microsoft.com/winfx/2006/xaml"">

    <!-- Modern Primary / Accent Button with crisp hover & focus states -->
    <Style x:Key=""ModernButton"" TargetType=""Button"">
        <Setter Property=""Foreground"" Value=""#F1F5F9""/>
        <Setter Property=""Background"" Value=""#232833""/>
        <Setter Property=""BorderBrush"" Value=""#353D4D""/>
        <Setter Property=""BorderThickness"" Value=""1""/>
        <Setter Property=""Padding"" Value=""14,8""/>
        <Setter Property=""FontSize"" Value=""12.5""/>
        <Setter Property=""FontWeight"" Value=""SemiBold""/>
        <Setter Property=""Cursor"" Value=""Hand""/>
        <Setter Property=""SnapsToDevicePixels"" Value=""True""/>
        <Setter Property=""Template"">
            <Setter.Value>
                <ControlTemplate TargetType=""Button"">
                    <Border x:Name=""bd""
                            Background=""{TemplateBinding Background}""
                            BorderBrush=""{TemplateBinding BorderBrush}""
                            BorderThickness=""{TemplateBinding BorderThickness}""
                            CornerRadius=""8""
                            Padding=""{TemplateBinding Padding}"">
                        <ContentPresenter HorizontalAlignment=""Center"" VerticalAlignment=""Center""/>
                    </Border>
                    <ControlTemplate.Triggers>
                        <Trigger Property=""IsMouseOver"" Value=""True"">
                            <Setter TargetName=""bd"" Property=""Opacity"" Value=""0.88""/>
                            <Setter TargetName=""bd"" Property=""BorderBrush"" Value=""#64748B""/>
                        </Trigger>
                        <Trigger Property=""IsPressed"" Value=""True"">
                            <Setter TargetName=""bd"" Property=""Opacity"" Value=""0.74""/>
                        </Trigger>
                        <Trigger Property=""IsKeyboardFocused"" Value=""True"">
                            <Setter TargetName=""bd"" Property=""BorderBrush"" Value=""#93C5FD""/>
                        </Trigger>
                        <Trigger Property=""IsEnabled"" Value=""False"">
                            <Setter TargetName=""bd"" Property=""Opacity"" Value=""0.45""/>
                        </Trigger>
                    </ControlTemplate.Triggers>
                </ControlTemplate>
            </Setter.Value>
        </Setter>
    </Style>

    <!-- Modern Toggle Switch -->
    <Style x:Key=""ToggleSwitch"" TargetType=""CheckBox"">
        <Setter Property=""Cursor"" Value=""Hand""/>
        <Setter Property=""VerticalAlignment"" Value=""Center""/>
        <Setter Property=""Template"">
            <Setter.Value>
                <ControlTemplate TargetType=""CheckBox"">
                    <Border x:Name=""Track"" Width=""44"" Height=""24"" CornerRadius=""12""
                            Background=""#2A303D"" BorderBrush=""#3A4252"" BorderThickness=""1"">
                        <Ellipse x:Name=""Thumb"" Width=""18"" Height=""18"" Fill=""#CBD5E1""
                                 HorizontalAlignment=""Left"" Margin=""2,0,2,0""/>
                    </Border>
                    <ControlTemplate.Triggers>
                        <Trigger Property=""IsChecked"" Value=""True"">
                            <Setter TargetName=""Track"" Property=""Background"" Value=""#0084EB""/>
                            <Setter TargetName=""Track"" Property=""BorderBrush"" Value=""#38A3F5""/>
                            <Setter TargetName=""Thumb"" Property=""Fill"" Value=""#FFFFFF""/>
                            <Setter TargetName=""Thumb"" Property=""HorizontalAlignment"" Value=""Right""/>
                        </Trigger>
                        <Trigger Property=""IsMouseOver"" Value=""True"">
                            <Setter TargetName=""Track"" Property=""BorderBrush"" Value=""#64748B""/>
                        </Trigger>
                    </ControlTemplate.Triggers>
                </ControlTemplate>
            </Setter.Value>
        </Setter>
    </Style>

    <!-- Dark TextBox -->
    <Style TargetType=""TextBox"">
        <Setter Property=""Background"" Value=""#12151B""/>
        <Setter Property=""Foreground"" Value=""#F1F5F9""/>
        <Setter Property=""CaretBrush"" Value=""#F1F5F9""/>
        <Setter Property=""BorderBrush"" Value=""#2E3543""/>
        <Setter Property=""BorderThickness"" Value=""1""/>
        <Setter Property=""Padding"" Value=""10,7""/>
        <Setter Property=""FontSize"" Value=""12.5""/>
        <Setter Property=""Template"">
            <Setter.Value>
                <ControlTemplate TargetType=""TextBox"">
                    <Border x:Name=""bd"" Background=""{TemplateBinding Background}""
                            BorderBrush=""{TemplateBinding BorderBrush}""
                            BorderThickness=""{TemplateBinding BorderThickness}""
                            CornerRadius=""7"">
                        <ScrollViewer x:Name=""PART_ContentHost"" Margin=""{TemplateBinding Padding}""/>
                    </Border>
                    <ControlTemplate.Triggers>
                        <Trigger Property=""IsMouseOver"" Value=""True"">
                            <Setter TargetName=""bd"" Property=""BorderBrush"" Value=""#475569""/>
                        </Trigger>
                        <Trigger Property=""IsKeyboardFocused"" Value=""True"">
                            <Setter TargetName=""bd"" Property=""BorderBrush"" Value=""#0084EB""/>
                        </Trigger>
                    </ControlTemplate.Triggers>
                </ControlTemplate>
            </Setter.Value>
        </Setter>
    </Style>

    <!-- Dark ComboBox -->
    <Style TargetType=""ComboBox"">
        <Setter Property=""Foreground"" Value=""#F1F5F9""/>
        <Setter Property=""Background"" Value=""#12151B""/>
        <Setter Property=""BorderBrush"" Value=""#2E3543""/>
        <Setter Property=""BorderThickness"" Value=""1""/>
        <Setter Property=""Padding"" Value=""10,6""/>
        <Setter Property=""FontSize"" Value=""12.5""/>
        <Setter Property=""Cursor"" Value=""Hand""/>
        <Setter Property=""Template"">
            <Setter.Value>
                <ControlTemplate TargetType=""ComboBox"">
                    <Grid>
                        <ToggleButton x:Name=""Toggle""
                                      IsChecked=""{Binding IsDropDownOpen, Mode=TwoWay, RelativeSource={RelativeSource TemplatedParent}}""
                                      Focusable=""False"" ClickMode=""Press""
                                      Background=""{TemplateBinding Background}""
                                      BorderBrush=""{TemplateBinding BorderBrush}""
                                      BorderThickness=""1"">
                            <ToggleButton.Template>
                                <ControlTemplate TargetType=""ToggleButton"">
                                    <Border x:Name=""bd"" Background=""{TemplateBinding Background}""
                                            BorderBrush=""{TemplateBinding BorderBrush}""
                                            BorderThickness=""1"" CornerRadius=""7"">
                                        <Grid>
                                            <Grid.ColumnDefinitions>
                                                <ColumnDefinition Width=""*""/>
                                                <ColumnDefinition Width=""28""/>
                                            </Grid.ColumnDefinitions>
                                            <Path Grid.Column=""1"" Data=""M 0,0 L 4,4 L 8,0"" Stroke=""#94A3B8""
                                                  StrokeThickness=""1.5"" HorizontalAlignment=""Center"" VerticalAlignment=""Center""/>
                                        </Grid>
                                    </Border>
                                    <ControlTemplate.Triggers>
                                        <Trigger Property=""IsMouseOver"" Value=""True"">
                                            <Setter TargetName=""bd"" Property=""BorderBrush"" Value=""#475569""/>
                                        </Trigger>
                                    </ControlTemplate.Triggers>
                                </ControlTemplate>
                            </ToggleButton.Template>
                        </ToggleButton>
                        <ContentPresenter IsHitTestVisible=""False""
                                          Content=""{TemplateBinding SelectionBoxItem}""
                                          Margin=""10,6,28,6""
                                          VerticalAlignment=""Center"" HorizontalAlignment=""Left""/>
                        <Popup IsOpen=""{TemplateBinding IsDropDownOpen}"" Placement=""Bottom"" AllowsTransparency=""True"" Focusable=""False"">
                            <Border Background=""#1B1F27"" BorderBrush=""#3B4456"" BorderThickness=""1"" CornerRadius=""7""
                                    MinWidth=""{TemplateBinding ActualWidth}"" Margin=""0,4,0,0"" Padding=""4"">
                                <ScrollViewer MaxHeight=""220"">
                                    <ItemsPresenter/>
                                </ScrollViewer>
                            </Border>
                        </Popup>
                    </Grid>
                </ControlTemplate>
            </Setter.Value>
        </Setter>
        <Setter Property=""ItemContainerStyle"">
            <Setter.Value>
                <Style TargetType=""ComboBoxItem"">
                    <Setter Property=""Foreground"" Value=""#F1F5F9""/>
                    <Setter Property=""Padding"" Value=""8,6""/>
                    <Setter Property=""Template"">
                        <Setter.Value>
                            <ControlTemplate TargetType=""ComboBoxItem"">
                                <Border x:Name=""bd"" Background=""Transparent"" CornerRadius=""5"" Padding=""{TemplateBinding Padding}"">
                                    <ContentPresenter/>
                                </Border>
                                <ControlTemplate.Triggers>
                                    <Trigger Property=""IsHighlighted"" Value=""True"">
                                        <Setter TargetName=""bd"" Property=""Background"" Value=""#2A3140""/>
                                    </Trigger>
                                    <Trigger Property=""IsSelected"" Value=""True"">
                                        <Setter TargetName=""bd"" Property=""Background"" Value=""#0084EB""/>
                                    </Trigger>
                                </ControlTemplate.Triggers>
                            </ControlTemplate>
                        </Setter.Value>
                    </Setter>
                </Style>
            </Setter.Value>
        </Setter>
    </Style>

    <!-- Slim Dark ScrollBar -->
    <Style TargetType=""ScrollBar"">
        <Setter Property=""Width"" Value=""8""/>
        <Setter Property=""MinWidth"" Value=""8""/>
        <Setter Property=""Background"" Value=""Transparent""/>
        <Setter Property=""Template"">
            <Setter.Value>
                <ControlTemplate TargetType=""ScrollBar"">
                    <Grid Background=""Transparent"">
                        <Track x:Name=""PART_Track"" IsDirectionReversed=""True"">
                            <Track.Thumb>
                                <Thumb>
                                    <Thumb.Template>
                                        <ControlTemplate TargetType=""Thumb"">
                                            <Border Background=""#363E4D"" CornerRadius=""4"" Margin=""1""/>
                                        </ControlTemplate>
                                    </Thumb.Template>
                                </Thumb>
                            </Track.Thumb>
                        </Track>
                    </Grid>
                </ControlTemplate>
            </Setter.Value>
        </Setter>
    </Style>

</ResourceDictionary>";
            return (ResourceDictionary)XamlReader.Parse(xaml);
        }
    }
}
