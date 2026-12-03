using System;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Threading;

namespace LanceSetup
{
    public partial class SetupWindow : Window
    {
        readonly Options options;
        readonly Payload payload;
        readonly bool uninstallMode;
        readonly string fatal;
        public int exitCode = ExitCodes.cancelled;
        public UninstallResult uninstallResult;
        InstallResult installResult;
        DataPaths data;
        string page;
        string uninstallDir;
        string existingVersion;
        string existingDir;
        string otherLance;
        bool runtimeFound = true;
        bool busy;
        bool succeeded;
        Action onAnswer;

        public SetupWindow(Options options, Payload payload, string fatal)
        {
            this.options = options;
            this.payload = payload;
            this.fatal = fatal;
            uninstallMode = options.uninstall;
            InitializeComponent();
            footerText.Text = "Lance " + (payload != null && payload.version.Length > 0 ? payload.version : SetupInfo.version) + (TestMode.active ? "  ·  teste " + TestMode.tag : "");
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

        void prepare()
        {
            if (fatal != null)
            {
                Title = uninstallMode ? "Desinstalar o Lance" : "Instalar o Lance";
                showFailure(fatal);
                return;
            }
            if (uninstallMode)
            {
                Title = "Desinstalar o Lance";
                uninstallDir = Uninstaller.locate(options.dir);
                data = DataPaths.resolve();
                if (uninstallDir == null) showFailure("Não encontrei uma instalação do Lance neste usuário.");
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
            if (!TestMode.active)
            {
                var target = safeFull(dirBox.Text);
                otherLance = LanceProcesses.elsewhere(target, true, true);
            }
            showWelcome();
        }

        void showWelcome()
        {
            setPage("welcome", "Instalar o Lance" + (payload.version.Length > 0 ? " " + payload.version : ""), "Clipes da tela com a placa NVIDIA");
            sizeText.Text = "Espaço necessário: " + SetupInfo.size(payload.unpackedSize) + "  ·  " + payload.fileCount + " arquivos";
            upgradeText.Visibility = existingVersion != null ? Visibility.Visible : Visibility.Collapsed;
            upgradeText.Text = existingVersion != null ? "Atualiza o Lance " + existingVersion + " instalado em " + existingDir + ". Configurações e clipes ficam." : "";
            runtimeCard.Visibility = runtimeFound ? Visibility.Collapsed : Visibility.Visible;
            otherText.Visibility = otherLance != null ? Visibility.Visible : Visibility.Collapsed;
            otherText.Text = otherLance != null ? "Outro Lance está aberto (" + otherLance + "). O instalador não mexe nele; feche-o pela bandeja (Sair) antes de abrir o instalado." : "";
            buttons(false, "Avançar", true);
        }

        void showOptions()
        {
            setPage("options", "Opções de instalação", "Escolha onde o Lance fica e como ele começa");
            validateDir();
            buttons(true, existingVersion != null && Dirs.same(safeFull(dirBox.Text) ?? "", existingDir) ? "Atualizar" : "Instalar", true);
        }

        void showUninstall()
        {
            setPage("uninstall", "Desinstalar o Lance", uninstallDir);
            uninstallText.Text = "Isto remove o Lance desta pasta, os atalhos e a inicialização com o Windows. O buffer de replay, os logs e o cache também são apagados, porque o buffer guarda o que passou na tela e no microfone.";
            configPathText.Text = data.roaming;
            clipsPathText.Text = data.clipsDir + (Dirs.same(data.recordingsDir, Path.Combine(data.clipsDir, "Gravacoes")) ? " (com Gravacoes e Exportados)" : " e " + data.recordingsDir);
            configCheck.IsChecked = options.deleteConfig;
            clipsCheck.IsChecked = options.deleteClips;
            buttons(false, "Desinstalar", true);
            nextButton.Style = (Style)FindResource("dangerButton");
        }

        void showProgress(string title, string subtitle)
        {
            setPage("progress", title, subtitle);
            progressBar.Value = 0;
            percentText.Text = "0%";
            statusText.Text = "Preparando...";
            detailText.Text = "";
            backButton.Visibility = Visibility.Collapsed;
            nextButton.Visibility = Visibility.Collapsed;
            cancelButton.Visibility = Visibility.Visible;
            cancelButton.IsEnabled = false;
        }

        void showInstalled(InstallResult r)
        {
            setPage("done", r.upgraded ? "Lance atualizado" : "Lance instalado", "Versão " + r.version);
            doneVisual(true);
            doneHeading.Text = "Tudo certo";
            doneText.Text = "O Lance " + r.version + " está em " + r.dir + ".";
            tips(new[] { "Ele fica no ícone da bandeja, perto do relógio. Fechar a janela não para a gravação.", "Alt+F10 salva os últimos 2 minutos; Alt+F11, os últimos 30 segundos; Alt+F9 começa e para uma gravação.", runtimeFound ? "Para desinstalar: Configurações do Windows > Aplicativos > Lance > Desinstalar." : "Instale o .NET Desktop Runtime 10 para abrir a janela do Lance. Até lá, o motor já grava pela bandeja." });
            buttons(false, "Concluir", false);
        }

        void showUninstalled(UninstallResult r)
        {
            setPage("done", r.complete ? "Lance desinstalado" : "Desinstalação incompleta", uninstallDir);
            doneVisual(r.complete);
            doneHeading.Text = r.complete ? "O Lance foi removido" : "Alguns arquivos ficaram";
            doneText.Text = r.complete ? "Os arquivos do programa, os atalhos e o buffer de replay foram apagados." : "Não consegui apagar: " + string.Join(", ", r.leftovers.Select(Path.GetFileName)) + ". Feche os programas que estejam usando esses arquivos e rode o desinstalador de novo.";
            tips(r.notes.Count > 0 ? r.notes.ToArray() : r.complete ? new[] { "Nada do Lance ficou neste computador." } : new string[0]);
            logButton.Visibility = r.complete ? Visibility.Collapsed : Visibility.Visible;
            buttons(false, "Fechar", false);
        }

        void showFailure(string message)
        {
            setPage("done", uninstallMode ? "A desinstalação não deu certo" : "A instalação não deu certo", "Lance");
            doneVisual(false);
            doneHeading.Text = "Algo deu errado";
            doneText.Text = message;
            tips(new[] { "Os detalhes estão no registro: " + Log.path });
            logButton.Visibility = Visibility.Visible;
            buttons(false, "Fechar", false);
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
            dirError.Text = problem ?? "";
            dirError.Visibility = problem != null ? Visibility.Visible : Visibility.Collapsed;
            dirHint.Visibility = problem != null ? Visibility.Collapsed : Visibility.Visible;
            if (page == "options")
            {
                var full = safeFull(dirBox.Text);
                nextButton.Content = existingVersion != null && full != null && Dirs.same(full, existingDir) ? "Atualizar" : "Instalar";
            }
            return problem == null;
        }

        static string safeFull(string text)
        {
            try { return string.IsNullOrWhiteSpace(text) ? null : Dirs.full(text); }
            catch (Exception) { return null; }
        }

        void onDirChanged(object sender, TextChangedEventArgs e)
        {
            if (page == "options") validateDir();
        }

        void onBrowse(object sender, RoutedEventArgs e)
        {
            try
            {
                var picked = FolderPicker.pick(new WindowInteropHelper(this).Handle, "Escolha onde instalar o Lance", safeFull(dirBox.Text));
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

        void ask(Action yes)
        {
            onAnswer = yes;
            questionText.Text = uninstallMode ? "Se ele estiver salvando um clipe, o desinstalador espera terminar antes de continuar." : "Se ele estiver salvando um clipe, o instalador espera terminar. Suas configurações e clipes não são tocados.";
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
            showProgress(existingVersion != null ? "Atualizando o Lance" : "Instalando o Lance", plan.dir);
            busy = true;
            try
            {
                var installer = new Installer(payload, plan, reporter());
                installResult = await Task.Run(() => installer.run());
                exitCode = ExitCodes.ok;
                succeeded = true;
                showInstalled(installResult);
            }
            catch (SetupError ex)
            {
                exitCode = ex.code;
                showFailure(ex.Message);
            }
            catch (Exception ex)
            {
                Log.error("instalação", ex);
                exitCode = ExitCodes.failed;
                showFailure("Erro inesperado: " + ex.Message);
            }
            finally
            {
                busy = false;
            }
        }

        async void runUninstall()
        {
            var plan = new UninstallPlan { dir = uninstallDir, deleteConfig = configCheck.IsChecked == true, deleteClips = clipsCheck.IsChecked == true };
            showProgress("Desinstalando o Lance", uninstallDir);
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
                showFailure(ex.Message);
            }
            catch (Exception ex)
            {
                Log.error("desinstalação", ex);
                exitCode = ExitCodes.failed;
                showFailure("Erro inesperado: " + ex.Message);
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

        static System.Windows.Media.Brush brush(string color) => new System.Windows.Media.SolidColorBrush((System.Windows.Media.Color)System.Windows.Media.ColorConverter.ConvertFromString(color));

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
                    await shot(dir, "erro");
                }
                else if (uninstallMode)
                {
                    await shot(dir, "u1-confirmar");
                    clipsCheck.IsChecked = true;
                    configCheck.IsChecked = true;
                    await shot(dir, "u2-confirmar-marcado");
                    ask(() => { });
                    await shot(dir, "u3-lance-aberto");
                    questionOverlay.Visibility = Visibility.Collapsed;
                    showProgress("Desinstalando o Lance", uninstallDir);
                    setProgress(0.62, "Apagando os arquivos do Lance...", "models\\vosk-pt");
                    await shot(dir, "u4-progresso");
                    showUninstalled(new UninstallResult { complete = true, notes = { "As configurações ficaram em " + data.roaming + ".", "Os clipes ficaram em " + data.clipsDir + "." } });
                    await shot(dir, "u5-pronto");
                    showUninstalled(new UninstallResult { complete = false, leftovers = { Path.Combine(uninstallDir, "ffmpeg") } });
                    await shot(dir, "u6-incompleta");
                }
                else
                {
                    await shot(dir, "1-boas-vindas");
                    runtimeFound = false;
                    existingVersion = "0.1.0";
                    existingDir = dirBox.Text;
                    otherLance = Path.Combine(TestMode.home, "Portatil", "Lance", Names.coreExe);
                    showWelcome();
                    await shot(dir, "2-boas-vindas-avisos");
                    runtimeFound = true;
                    existingVersion = null;
                    otherLance = null;
                    showOptions();
                    await shot(dir, "3-opcoes");
                    dirBox.Text = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
                    await shot(dir, "4-opcoes-erro");
                    dirBox.Text = Names.defaultInstallDir;
                    ask(() => { });
                    await shot(dir, "5-lance-aberto");
                    questionOverlay.Visibility = Visibility.Collapsed;
                    showProgress("Instalando o Lance", Names.defaultInstallDir);
                    setProgress(0.47, "Copiando os arquivos...", "models\\vosk-pt\\am\\final.mdl");
                    await shot(dir, "6-progresso");
                    showInstalled(new InstallResult { dir = Names.defaultInstallDir, version = payload.version, upgraded = false });
                    await shot(dir, "7-pronto");
                    showFailure("Algum arquivo em " + Names.defaultInstallDir + " está aberto em outro programa. Feche-o e tente de novo. Nada foi alterado.");
                    await shot(dir, "8-falha");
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
            var file = Path.Combine(dir, name + ".png");
            Native.capture(new WindowInteropHelper(this).Handle, file);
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
    }
}
