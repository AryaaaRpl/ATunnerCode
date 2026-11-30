using System;
using System.Windows;
using System.Windows.Markup;
using System.Windows.Media;

namespace T480sTuner.UI
{
    public static class ModernTheme
    {
        // Clean Slate Modern Palette (Friendly, Modern & Lightweight)
        public static readonly SolidColorBrush BgCanvas = BrushFromHex("#11151C");
        public static readonly SolidColorBrush BgSidebar = BrushFromHex("#151B24");
        public static readonly SolidColorBrush BgCard = BrushFromHex("#19202B");
        public static readonly SolidColorBrush BgCardElevated = BrushFromHex("#222B3A");
        public static readonly SolidColorBrush BgInput = BrushFromHex("#10141B");
        public static readonly SolidColorBrush BorderSubtle = BrushFromHex("#273142");
        public static readonly SolidColorBrush BorderHover = BrushFromHex("#3B4961");
        public static readonly SolidColorBrush TextPrimary = BrushFromHex("#F8FAFC");
        public static readonly SolidColorBrush TextSecondary = BrushFromHex("#94A3B8");
        public static readonly SolidColorBrush TextMuted = BrushFromHex("#64748B");

        public static readonly SolidColorBrush AccentVolt = BrushFromHex("#3B82F6");
        public static readonly SolidColorBrush AccentRed = BrushFromHex("#F43F5E");
        public static readonly SolidColorBrush AccentBlue = BrushFromHex("#38BDF8");
        public static readonly SolidColorBrush AccentGreen = BrushFromHex("#10B981");
        public static readonly SolidColorBrush AccentAmber = BrushFromHex("#F59E0B");

        public static void SetTabular(System.Windows.Controls.TextBlock tb)
        {
            if (tb != null)
                System.Windows.Documents.Typography.SetNumeralAlignment(tb, FontNumeralAlignment.Tabular);
        }

        static ModernTheme()
        {
            BgCanvas.Freeze(); BgSidebar.Freeze(); BgCard.Freeze(); BgCardElevated.Freeze();
            BgInput.Freeze(); BorderSubtle.Freeze(); BorderHover.Freeze();
            TextPrimary.Freeze(); TextSecondary.Freeze(); TextMuted.Freeze();
            AccentVolt.Freeze(); AccentRed.Freeze(); AccentBlue.Freeze(); AccentGreen.Freeze(); AccentAmber.Freeze();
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
        <Setter Property=""Foreground"" Value=""#F8FAFC""/>
        <Setter Property=""Background"" Value=""#1D222E""/>
        <Setter Property=""BorderBrush"" Value=""#2C3445""/>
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
                            CornerRadius=""7""
                            Padding=""{TemplateBinding Padding}"">
                        <ContentPresenter HorizontalAlignment=""Center"" VerticalAlignment=""Center""/>
                    </Border>
                    <ControlTemplate.Triggers>
                        <Trigger Property=""IsMouseOver"" Value=""True"">
                            <Setter TargetName=""bd"" Property=""Opacity"" Value=""0.90""/>
                            <Setter TargetName=""bd"" Property=""BorderBrush"" Value=""#475569""/>
                        </Trigger>
                        <Trigger Property=""IsPressed"" Value=""True"">
                            <Setter TargetName=""bd"" Property=""Opacity"" Value=""0.76""/>
                        </Trigger>
                        <Trigger Property=""IsKeyboardFocused"" Value=""True"">
                            <Setter TargetName=""bd"" Property=""BorderBrush"" Value=""#3B82F6""/>
                        </Trigger>
                        <Trigger Property=""IsEnabled"" Value=""False"">
                            <Setter TargetName=""bd"" Property=""Opacity"" Value=""0.45""/>
                        </Trigger>
                    </ControlTemplate.Triggers>
                </ControlTemplate>
            </Setter.Value>
        </Setter>
    </Style>

    <!-- Subtle Secondary Button -->
    <Style x:Key=""SecondaryButton"" TargetType=""Button"" BasedOn=""{StaticResource ModernButton}"">
        <Setter Property=""Background"" Value=""#161A23""/>
        <Setter Property=""BorderBrush"" Value=""#222836""/>
        <Setter Property=""Foreground"" Value=""#CBD5E1""/>
    </Style>

    <!-- Modern Toggle Switch -->
    <Style x:Key=""ToggleSwitch"" TargetType=""CheckBox"">
        <Setter Property=""Cursor"" Value=""Hand""/>
        <Setter Property=""VerticalAlignment"" Value=""Center""/>
        <Setter Property=""Template"">
            <Setter.Value>
                <ControlTemplate TargetType=""CheckBox"">
                    <Border x:Name=""Track"" Width=""42"" Height=""22"" CornerRadius=""11""
                            Background=""#1D222E"" BorderBrush=""#2C3445"" BorderThickness=""1"">
                        <Ellipse x:Name=""Thumb"" Width=""16"" Height=""16"" Fill=""#94A3B8""
                                 HorizontalAlignment=""Left"" Margin=""2,0,2,0""/>
                    </Border>
                    <ControlTemplate.Triggers>
                        <Trigger Property=""IsChecked"" Value=""True"">
                            <Setter TargetName=""Track"" Property=""Background"" Value=""#3B82F6""/>
                            <Setter TargetName=""Track"" Property=""BorderBrush"" Value=""#60A5FA""/>
                            <Setter TargetName=""Thumb"" Property=""Fill"" Value=""#FFFFFF""/>
                            <Setter TargetName=""Thumb"" Property=""HorizontalAlignment"" Value=""Right""/>
                        </Trigger>
                        <Trigger Property=""IsMouseOver"" Value=""True"">
                            <Setter TargetName=""Track"" Property=""BorderBrush"" Value=""#475569""/>
                        </Trigger>
                    </ControlTemplate.Triggers>
                </ControlTemplate>
            </Setter.Value>
        </Setter>
    </Style>

    <!-- Dark TextBox -->
    <Style TargetType=""TextBox"">
        <Setter Property=""Background"" Value=""#0E1117""/>
        <Setter Property=""Foreground"" Value=""#F8FAFC""/>
        <Setter Property=""CaretBrush"" Value=""#F8FAFC""/>
        <Setter Property=""BorderBrush"" Value=""#222836""/>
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
                            <Setter TargetName=""bd"" Property=""BorderBrush"" Value=""#364054""/>
                        </Trigger>
                        <Trigger Property=""IsKeyboardFocused"" Value=""True"">
                            <Setter TargetName=""bd"" Property=""BorderBrush"" Value=""#0EA5E9""/>
                        </Trigger>
                    </ControlTemplate.Triggers>
                </ControlTemplate>
            </Setter.Value>
        </Setter>
    </Style>

    <!-- Dark ComboBox -->
    <Style TargetType=""ComboBox"">
        <Setter Property=""Foreground"" Value=""#F8FAFC""/>
        <Setter Property=""Background"" Value=""#0E1117""/>
        <Setter Property=""BorderBrush"" Value=""#222836""/>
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
                                            <Setter TargetName=""bd"" Property=""BorderBrush"" Value=""#364054""/>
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
                            <Border Background=""#161A23"" BorderBrush=""#364054"" BorderThickness=""1"" CornerRadius=""7""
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
                    <Setter Property=""Foreground"" Value=""#F8FAFC""/>
                    <Setter Property=""Padding"" Value=""8,6""/>
                    <Setter Property=""Template"">
                        <Setter.Value>
                            <ControlTemplate TargetType=""ComboBoxItem"">
                                <Border x:Name=""bd"" Background=""Transparent"" CornerRadius=""5"" Padding=""{TemplateBinding Padding}"">
                                    <ContentPresenter/>
                                </Border>
                                <ControlTemplate.Triggers>
                                    <Trigger Property=""IsHighlighted"" Value=""True"">
                                        <Setter TargetName=""bd"" Property=""Background"" Value=""#1D222E""/>
                                    </Trigger>
                                    <Trigger Property=""IsSelected"" Value=""True"">
                                        <Setter TargetName=""bd"" Property=""Background"" Value=""#0EA5E9""/>
                                    </Trigger>
                                </ControlTemplate.Triggers>
                            </ControlTemplate>
                        </Setter.Value>
                    </Setter>
                </Style>
            </Setter.Value>
        </Setter>
    </Style>

    <!-- Sleek Dark Slider -->
    <Style TargetType=""Slider"">
        <Setter Property=""Focusable"" Value=""False""/>
        <Setter Property=""SnapsToDevicePixels"" Value=""True""/>
        <Setter Property=""Cursor"" Value=""Hand""/>
        <Setter Property=""Template"">
            <Setter.Value>
                <ControlTemplate TargetType=""Slider"">
                    <Grid VerticalAlignment=""Center"" Height=""24"">
                        <Border Height=""4"" CornerRadius=""2"" Background=""#222836"" VerticalAlignment=""Center""/>
                        <Track x:Name=""PART_Track"">
                            <Track.DecreaseRepeatButton>
                                <RepeatButton Command=""Slider.DecreaseLarge"" Focusable=""False"">
                                    <RepeatButton.Template>
                                        <ControlTemplate TargetType=""RepeatButton"">
                                            <Border Height=""4"" CornerRadius=""2"" Background=""#3B82F6"" VerticalAlignment=""Center""/>
                                        </ControlTemplate>
                                    </RepeatButton.Template>
                                </RepeatButton>
                            </Track.DecreaseRepeatButton>
                            <Track.IncreaseRepeatButton>
                                <RepeatButton Command=""Slider.IncreaseLarge"" Focusable=""False"">
                                    <RepeatButton.Template>
                                        <ControlTemplate TargetType=""RepeatButton"">
                                            <Border Height=""4"" Background=""Transparent"" VerticalAlignment=""Center""/>
                                        </ControlTemplate>
                                    </RepeatButton.Template>
                                </RepeatButton>
                            </Track.IncreaseRepeatButton>
                            <Track.Thumb>
                                <Thumb Width=""14"" Height=""14"">
                                    <Thumb.Template>
                                        <ControlTemplate TargetType=""Thumb"">
                                            <Ellipse x:Name=""knob"" Fill=""#F8FAFC"" Stroke=""#3B82F6"" StrokeThickness=""2""/>
                                            <ControlTemplate.Triggers>
                                                <Trigger Property=""IsMouseOver"" Value=""True"">
                                                    <Setter TargetName=""knob"" Property=""Fill"" Value=""#60A5FA""/>
                                                </Trigger>
                                            </ControlTemplate.Triggers>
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

    <!-- Slim Dark ScrollBar -->
    <Style TargetType=""ScrollBar"">
        <Setter Property=""Width"" Value=""6""/>
        <Setter Property=""MinWidth"" Value=""6""/>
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
                                            <Border x:Name=""tbd"" Background=""#2C3445"" CornerRadius=""3"" Margin=""1""/>
                                            <ControlTemplate.Triggers>
                                                <Trigger Property=""IsMouseOver"" Value=""True"">
                                                    <Setter TargetName=""tbd"" Property=""Background"" Value=""#475569""/>
                                                </Trigger>
                                            </ControlTemplate.Triggers>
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
