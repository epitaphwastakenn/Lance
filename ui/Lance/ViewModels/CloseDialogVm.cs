using System.Windows.Input;
using Lance.Services;

namespace Lance.ViewModels;

public sealed class CloseDialogVm : DialogVm
{
    public CloseDialogVm(bool recording)
    {
        this.recording = recording;
        trayCommand = new Command(() => pick(CloseAction.Tray));
        quitCommand = new Command(() => pick(CloseAction.Quit));
    }

    public bool recording { get; }
    public bool dontAsk { get; set => set(ref field, value); }
    public CloseAction choice { get; private set; } = CloseAction.Cancel;
    public ICommand trayCommand { get; }
    public ICommand quitCommand { get; }

    void pick(CloseAction a)
    {
        choice = a;
        close(true);
    }
}
