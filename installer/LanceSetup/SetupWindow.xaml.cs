using System;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;

namespace LanceSetup
{
    public partial class SetupWindow : Window
    {
        readonly Options options;
        readonly Payload payload;
        readonly bool uninstallMode;
        readonly Msg fatal;
        public int exitCode = ExitCodes.cancelled;
        public UninstallResult uninstallResult;
        public Msg failure;
        InstallResult installResult;
        DataPaths data;
        string page;
        string uninstallDir;
        string existingVersion;
        string existingDir;
        string otherLance;
        string progressTitle;
        string progressSubtitle;
        bool runtimeFound = true;
        bool busy;
        bool succeeded;
        bool languageChosen;
        Action onAnswer;
        Action render;
        ResourceDictionary strings;

        public SetupWindow(Options options, Payload payload, Msg fatal)
        {
            this.options = options;
            this.payload = payload;
            this.fatal = fatal;
            uninstallMode = options.uninstall;
            InitializeComponent();
            applyStrings();
            if (TestMode.shotsDir != null)
            {
                WindowStartupLocation = WindowStartupLocation.Manual;
                ShowActivated = false;
                ShowInTaskbar = false;
            }
            SourceInitialized += (s, e) => onSourceInitialized();
            ContentRendered += onContentRendered;
            Closing += (s, e) => { if (busy) e.Cancel = true; };
            prepare();
        }

        void applyStrings()
        {
            var next = T.dictionary();
            if (strings != null) Resources.MergedDictionaries.Remove(strings);
            strings = next;
            Resources.MergedDictionaries.Add(strings);
            Title = T.t(uninstallMode ? "setup.window.uninstall" : "setup.window.install");
            footerText.Text = "Lance " + (payload != null && payload.version.Length > 0 ? payload.version : SetupInfo.version) + (TestMode.active ? "  ·  " + T.f("setup.footer.test", TestMode.tag) : "");
            langButton(langEn, T.lang == T.en);
            langButton(langPt, T.lang == T.pt);
            if (questionOverlay.Visibility == Visibility.Visible) questionText.Text = questionMessage();
        }

        void langButton(Button button, bool current)
        {
            button.Foreground = (Brush)FindResource(current ? "text1Brush" : "accentTextBrush");
            button.FontWeight = current ? FontWeights.SemiBold : FontWeights.Normal;
        }

        void switchLanguage(string tag)
        {
            if (T.lang == tag) return;
            languageChosen = true;
            T.apply(tag);
            Log.write("idioma trocado na janela: " + T.lang);
            applyStrings();
            render?.Invoke();
        }

        void onLangEn(object sender, RoutedEventArgs e) => switchLanguage(T.en);

        void onLangPt(object sender, RoutedEventArgs e) => switchLanguage(T.pt);

        void prepare()
        {
            if (fatal != null)
            {
                showFailure(fatal);
                return;
            }
            if (uninstallMode)
            {
                uninstallDir = Uninstaller.locate(options.dir);
                data = DataPaths.resolve();
                configCheck.IsChecked = options.deleteConfig;
                clipsCheck.IsChecked = options.deleteClips;
                if (uninstallDir == null) showFailure(new Msg("setup.error.notFoundUser"));
                else showUninstall();
                return;
            }
            runtimeFound = DotnetRuntime.desktop10Installed();
            existingDir = Registration.registeredLocation();
            existingVersion = existingDir != null && Directory.Exists(existingDir) ? Registration.registeredVersion() : null;
            dirBox.Text = options.dir ?? (existingVersion != null ? existingDir : Names.defaultInstallDir);
            desktopCheck.IsChecked = options.desktop;
            autostartCheck.IsChecked = options.autostart;
            launchCheck.IsChecked = options.launch;
            if (!TestMode.active) otherLance = LanceProcesses.elsewhere(Dirs.tryFull(dirBox.Text), true, true);
            showWelcome();
        }

        void showWelcome()
        {
            render = showWelcome;
            setPage("welcome", T.t("setup.window.install") + (payload.version.Length > 0 ? " " + payload.version : ""), T.t("setup.tagline"));
            sizeText.Text = T.f("setup.welcome.size", SetupInfo.size(payload.unpackedSize), payload.fileCount);
            upgradeText.Visibility = existingVersion != null ? Visibility.Visible : Visibility.Collapsed;
            upgradeText.Text = existingVersion != null ? T.f("setup.welcome.upgrade", existingVersion, existingDir) : "";
            runtimeCard.Visibility = runtimeFound ? Visibility.Collapsed : Visibility.Visible;
            otherText.Visibility = otherLance != null ? Visibility.Visible : Visibility.Collapsed;
            otherText.Text = otherLance != null ? T.f("setup.welcome.other", otherLance) : "";
            buttons(false, T.t("setup.button.next"), true);
        }

        void showOptions()
        {
            render = showOptions;
            setPage("options", T.t("setup.options.title"), T.t("setup.options.subtitle"));
            validateDir();
            buttons(true, nextLabel(), true);
        }

        string nextLabel()
        {
            var full = Dirs.tryFull(dirBox.Text);
            return T.t(existingVersion != null && full != null && Dirs.same(full, existingDir) ? "setup.button.update" : "setup.button.install");
        }

        void showUninstall()
        {
            render = showUninstall;
            setPage("uninstall", T.t("setup.window.uninstall"), uninstallDir);
            uninstallText.Text = T.t("setup.uninstall.body");
            configPathText.Text = data.roaming;
            clipsPathText.Text = clipsText();
            buttons(false, T.t("setup.button.uninstall"), true);
            nextButton.Style = (Style)FindResource("dangerButton");
        }

        string clipsText()
        {
            var recordings = Dirs.tryFull(data.recordingsDir) ?? data.recordingsDir;
            var inside = Dirs.same(Path.GetDirectoryName(recordings) ?? "", data.clipsDir);
            return data.clipsDir + " " + (inside ? T.f("setup.uninstall.clipsWith", Path.GetFileName(recordings), Path.GetFileName(data.exportsDir)) : T.f("setup.uninstall.clipsAnd", recordings));
        }

        void showProgress(string titleKey, string subtitle)
        {
            progressTitle = titleKey;
            progressSubtitle = subtitle;
            renderProgress();
            progressBar.Value = 0;
            percentText.Text = "0%";
            statusText.Text = T.t("setup.status.preparing");
            detailText.Text = "";
            backButton.Visibility = Visibility.Collapsed;
            nextButton.Visibility = Visibility.Collapsed;
            cancelButton.Visibility = Visibility.Visible;
            cancelButton.IsEnabled = false;
        }

        void renderProgress()
        {
            render = renderProgress;
            setPage("progress", T.t(progressTitle), progressSubtitle);
        }

        void showInstalled(InstallResult r)
        {
            render = () => showInstalled(r);
            setPage("done", T.t(r.upgraded ? "setup.done.updated" : "setup.done.installed"), T.f("setup.done.version", r.version));
            doneVisual(true);
            doneHeading.Text = T.t("setup.done.heading");
            doneText.Text = T.f("setup.done.text", r.version, r.dir);
            tips(new[] { T.t("setup.tip.tray"), T.t("setup.tip.hotkeys"), T.t(runtimeFound ? "setup.tip.uninstall" : "setup.tip.runtime") });
            buttons(false, T.t("setup.button.finish"), false);
        }

        void showUninstalled(UninstallResult r)
        {
            render = () => showUninstalled(r);
            setPage("done", T.t(r.complete ? "setup.done.uninstalled" : "setup.done.uninstallIncomplete"), uninstallDir);
            doneVisual(r.complete);
            doneHeading.Text = T.t(r.complete ? "setup.done.removedHeading" : "setup.done.leftHeading");
            doneText.Text = r.complete ? T.t("setup.done.removedText") : T.f("setup.done.leftText", string.Join(", ", r.leftovers.Select(Path.GetFileName)));
            tips(r.notes.Count > 0 ? r.notes.Select(n => n.ToString()).ToArray() : r.complete ? new[] { T.t("setup.done.nothingLeft") } : new string[0]);
            logButton.Visibility = r.complete ? Visibility.Collapsed : Visibility.Visible;
            buttons(false, T.t("setup.button.close"), false);
        }

        void showFailure(Msg message)
        {
            failure = message;
            render = () => showFailure(message);
            setPage("done", T.t(uninstallMode ? "setup.fail.uninstall" : "setup.fail.install"), "Lance");
            doneVisual(false);
            doneHeading.Text = T.t("setup.fail.heading");
            doneText.Text = message.ToString();
            tips(new[] { T.f("setup.fail.logTip", Log.path) });
            logButton.Visibility = Visibility.Visible;
            buttons(false, T.t("setup.button.close"), false);
        }

        void doneVisual(bool ok)
        {
            doneMark.Visibility = ok ? Visibility.Visible : Visibility.Collapsed;
            failMark.Visibility = ok ? Visibility.Collapsed : Visibility.Visible;
            doneCircle.Fill = ok ? brush("#296CCB5F") : brush("#29FF99A4");
            logButton.Visibility = Visibility.Collapsed;
        }

        void tips(string[] lines)
        {
            tipsPanel.Children.Clear();
            tipsCard.Visibility = lines.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
            for (var i = 0; i < lines.Length; i++)
            {
                var row = new DockPanel { Margin = new Thickness(0, i == 0 ? 0 : 8, 0, 0) };
                row.Children.Add(new System.Windows.Shapes.Ellipse { Style = (Style)FindResource("bullet") });
                row.Children.Add(new TextBlock { Text = lines[i], Style = (Style)FindResource("body") });
                tipsPanel.Children.Add(row);
            }
        }

        void setPage(string name, string title, string subtitle)
        {
            page = name;
            titleText.Text = title;
            subtitleText.Text = subtitle ?? "";
            welcomePage.Visibility = name == "welcome" ? Visibility.Visible : Visibility.Collapsed;
            optionsPage.Visibility = name == "options" ? Visibility.Visible : Visibility.Collapsed;
            uninstallPage.Visibility = name == "uninstall" ? Visibility.Visible : Visibility.Collapsed;
            progressPage.Visibility = name == "progress" ? Visibility.Visible : Visibility.Collapsed;
            donePage.Visibility = name == "done" ? Visibility.Visible : Visibility.Collapsed;
            nextButton.Style = (Style)FindResource("accentButton");
        }

        void buttons(bool back, string next, bool cancel)
        {
            backButton.Visibility = back ? Visibility.Visible : Visibility.Collapsed;
            nextButton.Visibility = Visibility.Visible;
            nextButton.Content = next;
            nextButton.IsEnabled = true;
            cancelButton.Visibility = cancel ? Visibility.Visible : Visibility.Collapsed;
            cancelButton.IsEnabled = true;
        }

        bool validateDir()
        {
            if (payload == null) return false;
            var problem = Installer.validate(dirBox.Text, payload.unpackedSize);
            dirError.Text = problem?.ToString() ?? "";
            dirError.Visibility = problem != null ? Visibility.Visible : Visibility.Collapsed;
            dirHint.Visibility = problem != null ? Visibility.Collapsed : Visibility.Visible;
            if (page == "options") nextButton.Content = nextLabel();
            return problem == null;
        }

        void onDirChanged(object sender, TextChangedEventArgs e)
        {
            if (page == "options") validateDir();
        }

        void onBrowse(object sender, RoutedEventArgs e)
        {
            try
            {
                var picked = FolderPicker.pick(new WindowInteropHelper(this).Handle, T.t("setup.options.browseTitle"), Dirs.tryFull(dirBox.Text));
                if (picked == null) return;
                var full = Dirs.full(picked);
                if (!string.Equals(Path.GetFileName(full), "Lance", StringComparison.OrdinalIgnoreCase) && !Dirs.looksLikeLance(full)) full = Path.Combine(full, "Lance");
                dirBox.Text = full;
            }
            catch (Exception ex)
            {
                Log.error("Procurar", ex);
            }
        }

        void onRuntimeDownload(object sender, RoutedEventArgs e) => DotnetRuntime.openDownloadPage();

        void onOpenLog(object sender, RoutedEventArgs e)
        {
            try { Process.Start(new ProcessStartInfo(Log.path) { UseShellExecute = true })?.Dispose(); }
            catch (Exception ex) { Log.error("abrindo o registro", ex); }
        }

        void onClipsToggled(object sender, RoutedEventArgs e)
        {
            clipsWarning.FontWeight = clipsCheck.IsChecked == true ? FontWeights.SemiBold : FontWeights.Normal;
        }

        void onBack(object sender, RoutedEventArgs e)
        {
            if (page == "options") showWelcome();
        }

        void onCancel(object sender, RoutedEventArgs e)
        {
            if (!busy) Close();
        }

        void onNext(object sender, RoutedEventArgs e)
        {
            switch (page)
            {
                case "welcome": showOptions(); break;
                case "options": beginInstall(); break;
                case "uninstall": beginUninstall(); break;
                case "done": finish(); break;
            }
        }

        void finish()
        {
            if (succeeded && !uninstallMode && launchCheck.IsChecked == true && installResult != null) Launcher.start(installResult.dir, runtimeFound);
            Close();
        }

        void beginInstall()
        {
            if (!validateDir()) return;
            var plan = new InstallPlan { dir = Dirs.full(dirBox.Text.Trim().Trim('"')), desktop = desktopCheck.IsChecked == true, autostart = autostartCheck.IsChecked == true };
            if (LanceProcesses.anyRunning(plan.dir)) ask(() => runInstall(plan));
            else runInstall(plan);
        }

        void beginUninstall()
        {
            if (LanceProcesses.anyRunning(uninstallDir)) ask(runUninstall);
            else runUninstall();
        }

        string questionMessage() => T.t(uninstallMode ? "setup.question.uninstall" : "setup.question.install");

        void ask(Action yes)
        {
            onAnswer = yes;
            questionText.Text = questionMessage();
            questionOverlay.Visibility = Visibility.Visible;
            if (IsActive) questionYes.Focus();
        }

        void onQuestionYes(object sender, RoutedEventArgs e)
        {
            questionOverlay.Visibility = Visibility.Collapsed;
            var action = onAnswer;
            onAnswer = null;
            action?.Invoke();
        }

        void onQuestionNo(object sender, RoutedEventArgs e)
        {
            questionOverlay.Visibility = Visibility.Collapsed;
            onAnswer = null;
        }

        async void runInstall(InstallPlan plan)
        {
            showProgress(existingVersion != null ? "setup.progress.updating" : "setup.progress.installing", plan.dir);
            busy = true;
            try
            {
                var installer = new Installer(payload, plan, reporter());
                installResult = await Task.Run(() => installer.run());
                exitCode = ExitCodes.ok;
                succeeded = true;
                seedLanguage();
                showInstalled(installResult);
            }
            catch (SetupError ex)
            {
                exitCode = ex.code;
                showFailure(ex.msg);
            }
            catch (Exception ex)
            {
                Log.error("instalação", ex);
                exitCode = ExitCodes.failed;
                showFailure(new Msg("setup.error.unexpected", ex.Message));
            }
            finally
            {
                busy = false;
            }
        }

        void seedLanguage()
        {
            if (!languageChosen || T.lang != T.pt) return;
            try
            {
                var roaming = DataPaths.resolve().roaming;
                var config = Path.Combine(roaming, "config.json");
                if (File.Exists(config)) return;
                Directory.CreateDirectory(roaming);
                File.WriteAllText(config, "{ \"version\": 2, \"general\": { \"language\": \"pt-BR\" } }\n", new UTF8Encoding(false));
                Log.write("idioma escolhido no instalador gravado para o app: " + config);
            }
            catch (Exception ex)
            {
                Log.error("gravando o idioma do app", ex);
            }
        }

        async void runUninstall()
        {
            var plan = new UninstallPlan { dir = uninstallDir, deleteConfig = configCheck.IsChecked == true, deleteClips = clipsCheck.IsChecked == true };
            showProgress("setup.progress.uninstalling", uninstallDir);
            busy = true;
            try
            {
                uninstallResult = await Task.Run(() => Uninstaller.run(plan, reporter()));
                exitCode = uninstallResult.complete ? ExitCodes.ok : ExitCodes.partial;
                succeeded = uninstallResult.complete;
                showUninstalled(uninstallResult);
            }
            catch (SetupError ex)
            {
                exitCode = ex.code;
                showFailure(ex.msg);
            }
            catch (Exception ex)
            {
                Log.error("desinstalação", ex);
                exitCode = ExitCodes.failed;
                showFailure(new Msg("setup.error.unexpected", ex.Message));
            }
            finally
            {
                busy = false;
            }
        }

        Report reporter()
        {
            var last = DateTime.MinValue;
            string lastStatus = null;
            return (f, status, detail) =>
            {
                var now = DateTime.UtcNow;
                if (status == lastStatus && (now - last).TotalMilliseconds < 80 && f < 1) return;
                last = now;
                lastStatus = status;
                Dispatcher.BeginInvoke(new Action(() => setProgress(f, status, detail)));
            };
        }

        void setProgress(double f, string status, string detail)
        {
            var percent = Math.Max(0, Math.Min(100, f * 100));
            progressBar.Value = percent;
            percentText.Text = ((int)percent) + "%";
            statusText.Text = status;
            detailText.Text = detail ?? "";
        }

        static Brush brush(string color) => new SolidColorBrush((Color)ColorConverter.ConvertFromString(color));

        void onSourceInitialized()
        {
            var hwnd = new WindowInteropHelper(this).Handle;
            Native.darkTitleBar(hwnd);
            if (TestMode.shotsDir != null && HwndSource.FromHwnd(hwnd) is HwndSource source) source.CompositionTarget.RenderMode = RenderMode.SoftwareOnly;
            if (TestMode.shotsDir != null && TestMode.monitor != null) Native.moveToMonitor(hwnd, TestMode.monitor);
        }

        void onContentRendered(object sender, EventArgs e)
        {
            if (TestMode.shotsDir != null) runShots();
        }

        async void runShots()
        {
            var dir = TestMode.shotsDir;
            Directory.CreateDirectory(dir);
            Log.write("capturas de tela em " + dir + "; janela em " + Native.rectText(new WindowInteropHelper(this).Handle));
            try
            {
                if (fatal != null)
                {
                    await shot(dir, "error");
                }
                else if (uninstallMode)
                {
                    await shot(dir, "u1-confirm");
                    clipsCheck.IsChecked = true;
                    configCheck.IsChecked = true;
                    await shot(dir, "u2-confirm-checked");
                    ask(() => { });
                    await shot(dir, "u3-lance-open");
                    questionOverlay.Visibility = Visibility.Collapsed;
                    showProgress("setup.progress.uninstalling", uninstallDir);
                    setProgress(0.62, T.t("setup.status.removingFiles"), "models\\vosk-pt");
                    await shot(dir, "u4-progress");
                    showUninstalled(new UninstallResult { complete = true, notes = { new Msg("setup.note.configKept", data.roaming), new Msg("setup.note.clipsKept", data.clipsDir) } });
                    await shot(dir, "u5-done");
                    showUninstalled(new UninstallResult { complete = false, leftovers = { Path.Combine(uninstallDir, "ffmpeg") } });
                    await shot(dir, "u6-incomplete");
                }
                else
                {
                    await shot(dir, "1-welcome");
                    runtimeFound = false;
                    existingVersion = "0.1.0";
                    existingDir = dirBox.Text;
                    otherLance = Path.Combine(TestMode.home, "Portatil", "Lance", Names.coreExe);
                    showWelcome();
                    await shot(dir, "2-welcome-notices");
                    runtimeFound = true;
                    existingVersion = null;
                    otherLance = null;
                    showOptions();
                    await shot(dir, "3-options");
                    dirBox.Text = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
                    await shot(dir, "4-options-error");
                    dirBox.Text = Names.defaultInstallDir;
                    ask(() => { });
                    await shot(dir, "5-lance-open");
                    questionOverlay.Visibility = Visibility.Collapsed;
                    showProgress("setup.progress.installing", Names.defaultInstallDir);
                    setProgress(0.47, T.t("setup.status.copying"), "models\\vosk-en\\am\\final.mdl");
                    await shot(dir, "6-progress");
                    showInstalled(new InstallResult { dir = Names.defaultInstallDir, version = payload.version, upgraded = false });
                    await shot(dir, "7-done");
                    showFailure(Msg.join(new Msg("setup.fail.inUse", Names.defaultInstallDir), new Msg("setup.error.nothingChanged")));
                    await shot(dir, "8-failure");
                    showWelcome();
                    switchLanguage(T.lang == T.en ? T.pt : T.en);
                    await shot(dir, "9-switched");
                }
            }
            catch (Exception ex)
            {
                Log.error("capturas", ex);
            }
            exitCode = ExitCodes.ok;
            Close();
        }

        async Task shot(string dir, string name)
        {
            UpdateLayout();
            await Dispatcher.InvokeAsync(() => { }, DispatcherPriority.ApplicationIdle);
            await Task.Delay(350);
            var file = Path.Combine(dir, T.lang + "-" + name + ".png");
            if (TestMode.shotsRender) Native.render(this, file);
            else Native.capture(new WindowInteropHelper(this).Handle, file);
            Log.write("captura: " + file);
        }
    }

    static class Native
    {
        [StructLayout(LayoutKind.Sequential)]
        struct Rect
        {
            public int left;
            public int top;
            public int right;
            public int bottom;
        }

        [DllImport("dwmapi.dll", EntryPoint = "DwmSetWindowAttribute")]
        static extern int dwmSetWindowAttribute(IntPtr hwnd, int attribute, ref int value, int size);

        [DllImport("dwmapi.dll", EntryPoint = "DwmGetWindowAttribute")]
        static extern int dwmGetWindowAttribute(IntPtr hwnd, int attribute, out Rect value, int size);

        [DllImport("user32.dll", EntryPoint = "GetWindowRect")]
        static extern bool getWindowRect(IntPtr hwnd, out Rect rect);

        [DllImport("user32.dll", EntryPoint = "SetWindowPos")]
        static extern bool setWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int cx, int cy, uint flags);

        [DllImport("user32.dll", EntryPoint = "PrintWindow")]
        static extern bool printWindow(IntPtr hwnd, IntPtr hdc, uint flags);

        public static void darkTitleBar(IntPtr hwnd)
        {
            var on = 1;
            if (dwmSetWindowAttribute(hwnd, 20, ref on, 4) != 0) dwmSetWindowAttribute(hwnd, 19, ref on, 4);
            var caption = 0x00201E1E;
            dwmSetWindowAttribute(hwnd, 35, ref caption, 4);
        }

        public static void moveToMonitor(IntPtr hwnd, string device)
        {
            var screen = System.Windows.Forms.Screen.AllScreens.FirstOrDefault(s => string.Equals(s.DeviceName, device, StringComparison.OrdinalIgnoreCase));
            if (screen == null)
            {
                Log.write("monitor " + device + " não encontrado");
                return;
            }
            var area = screen.WorkingArea;
            setWindowPos(hwnd, IntPtr.Zero, area.X + 80, area.Y + 60, 0, 0, 0x0001 | 0x0004 | 0x0010);
        }

        public static string rectText(IntPtr hwnd)
        {
            getWindowRect(hwnd, out var r);
            return r.left + "," + r.top + " " + (r.right - r.left) + "x" + (r.bottom - r.top);
        }

        public static void capture(IntPtr hwnd, string file)
        {
            getWindowRect(hwnd, out var outer);
            if (dwmGetWindowAttribute(hwnd, 9, out var frame, Marshal.SizeOf(typeof(Rect))) != 0) frame = outer;
            var width = outer.right - outer.left;
            var height = outer.bottom - outer.top;
            using (var full = new System.Drawing.Bitmap(width, height))
            {
                using (var g = System.Drawing.Graphics.FromImage(full))
                {
                    var hdc = g.GetHdc();
                    try { printWindow(hwnd, hdc, 2); }
                    finally { g.ReleaseHdc(hdc); }
                }
                var crop = new System.Drawing.Rectangle(frame.left - outer.left, frame.top - outer.top, frame.right - frame.left, frame.bottom - frame.top);
                using (var cut = full.Clone(crop, full.PixelFormat)) cut.Save(file, System.Drawing.Imaging.ImageFormat.Png);
            }
        }

        public static void render(Window window, string file)
        {
            var content = (FrameworkElement)window.Content;
            var dpi = VisualTreeHelper.GetDpi(content);
            var size = new System.Windows.Rect(0, 0, content.ActualWidth, content.ActualHeight);
            var visual = new DrawingVisual();
            using (var dc = visual.RenderOpen())
            {
                dc.DrawRectangle(window.Background, null, size);
                dc.DrawRectangle(new VisualBrush(content), null, size);
            }
            var bitmap = new RenderTargetBitmap((int)Math.Ceiling(size.Width * dpi.DpiScaleX), (int)Math.Ceiling(size.Height * dpi.DpiScaleY), dpi.PixelsPerInchX, dpi.PixelsPerInchY, PixelFormats.Pbgra32);
            bitmap.Render(visual);
            var encoder = new PngBitmapEncoder();
            encoder.Frames.Add(BitmapFrame.Create(bitmap));
            using (var stream = File.Create(file)) encoder.Save(stream);
        }
    }
}
