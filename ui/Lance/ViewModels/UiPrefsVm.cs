using Lance.Services;

namespace Lance.ViewModels;

public sealed record LanguageOption(string tag, string name);

public sealed class UiPrefsVm : Observable
{
    public UiPrefsVm(ShellViewModel shell)
    {
        this.shell = shell;
        backdrop = buildBackdrop();
        closeAction = buildCloseAction();
        Loc.changed += relocalize;
    }

    public ShellViewModel shell { get; }
    public ChoiceGroup backdrop { get; private set => set(ref field, value); }
    public ChoiceGroup closeAction { get; private set => set(ref field, value); }
    public bool backdropSupported => Backdrop.supported(BackdropKind.Mica);
    public List<LanguageOption> languages { get; } = Loc.languages.Select(l => new LanguageOption(l.tag, l.name)).ToList();

    public LanguageOption? selectedLanguage
    {
        get => languages.FirstOrDefault(l => l.tag == Loc.language);
        set
        {
            if (value is null || value.tag == Loc.language) return;
            shell.setLanguage(value.tag);
        }
    }

    public void refresh()
    {
        backdrop.set(Backdrop.name(Backdrop.current));
        closeAction.set(CloseFlow.normalize(UiSettings.current.closeAction));
    }

    public void relocalize()
    {
        backdrop = buildBackdrop();
        closeAction = buildCloseAction();
        raise(nameof(selectedLanguage));
    }

    static ChoiceGroup buildBackdrop() => new([(Loc.t("appearance.none"), "none", Loc.t("appearance.noneDetail")), (Loc.t("appearance.mica"), "mica", Loc.t("appearance.micaDetail")), (Loc.t("appearance.acrylic"), "acrylic", Loc.t("appearance.acrylicDetail"))], Backdrop.name(Backdrop.current), v => Backdrop.set(Backdrop.parse((string)v)));

    static ChoiceGroup buildCloseAction() => new([(Loc.t("general.closeAsk"), "ask", null), (Loc.t("general.closeTray"), "tray", null), (Loc.t("general.closeQuit"), "quit", null)], CloseFlow.normalize(UiSettings.current.closeAction), v => { UiSettings.current.closeAction = (string)v; UiSettings.current.save(); });
}
