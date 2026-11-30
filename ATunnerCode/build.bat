@echo off
set CSC="C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
set WPF="C:\Windows\Microsoft.NET\Framework64\v4.0.30319\WPF"
if not exist %CSC% (
    echo Error: .NET Framework 4.0 csc.exe not found!
    exit /b 1
)
set OUT=..\ATunnerCode.exe
if "%~1" NEQ "" set OUT=%~1
%CSC% /nologo /target:winexe /platform:x64 /optimize+ /win32icon:app.ico /win32manifest:app.manifest /resource:notify.mp3,ATunnerCode.notify.mp3 /out:%OUT% ^
  /r:System.dll /r:System.Drawing.dll /r:System.Windows.Forms.dll /r:System.ServiceProcess.dll /r:System.Web.Extensions.dll /r:System.Management.dll /r:System.IO.Compression.FileSystem.dll /r:System.Security.dll /r:System.Net.Http.dll ^
  /r:System.Xaml.dll /r:%WPF%\WindowsBase.dll /r:%WPF%\PresentationCore.dll /r:%WPF%\PresentationFramework.dll ^
  Program.cs Core\NativeMethods.cs Core\NotificationHelper.cs Core\MemoryEngine.cs Core\CpuMonitor.cs Core\HardwareProfiler.cs Core\HardwareHealthEngine.cs Core\BatteryChargeThreshold.cs Core\ScreenTimeEngine.cs Core\GeminiAdvisor.cs Core\UpdateChecker.cs Core\PowerTuner.cs Core\ThrottleStopHelper.cs Core\SystemTweaks.cs Core\AppSettings.cs UI\UiIcons.cs UI\ModernTheme.cs UI\ToastWindow.cs UI\PresetEditorWindow.cs UI\MainWindow.cs
if %ERRORLEVEL% NEQ 0 (
    echo Build failed!
    exit /b %ERRORLEVEL%
)
echo Build succeeded: %OUT%
