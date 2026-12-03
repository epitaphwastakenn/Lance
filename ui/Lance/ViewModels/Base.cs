using System.ComponentModel;
using System.Runtime.CompilerServices;
using System.Windows.Input;

namespace Lance.ViewModels;

public abstract class Observable : INotifyPropertyChanged
{
    public event PropertyChangedEventHandler? PropertyChanged;

    protected bool set<T>(ref T field, T value, [CallerMemberName] string? name = null)
    {
        if (EqualityComparer<T>.Default.Equals(field, value)) return false;
        field = value;
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));
        return true;
    }

    protected void raise(string name) => PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));

    protected void raiseAll() => PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(null));
}

public sealed class Command(Action<object?> run, Func<object?, bool>? can = null) : ICommand
{
    public Command(Action run, Func<bool>? can = null) : this(_ => run(), can is null ? null : _ => can())
    {
    }

    public event EventHandler? CanExecuteChanged
    {
        add => CommandManager.RequerySuggested += value;
        remove => CommandManager.RequerySuggested -= value;
    }

    public bool CanExecute(object? parameter) => can?.Invoke(parameter) ?? true;

    public void Execute(object? parameter) => run(parameter);
}

public sealed class AsyncCommand(Func<object?, Task> run, Func<object?, bool>? can = null) : ICommand
{
    bool busy;

    public AsyncCommand(Func<Task> run, Func<bool>? can = null) : this(_ => run(), can is null ? null : _ => can())
    {
    }

    public event EventHandler? CanExecuteChanged
    {
        add => CommandManager.RequerySuggested += value;
        remove => CommandManager.RequerySuggested -= value;
    }

    public bool CanExecute(object? parameter) => !busy && (can?.Invoke(parameter) ?? true);

    public async void Execute(object? parameter)
    {
        if (busy) return;
        busy = true;
        CommandManager.InvalidateRequerySuggested();
        try
        {
            await run(parameter);
        }
        catch (Exception ex)
        {
            Services.Toasts.error(ex.Message);
        }
        finally
        {
            busy = false;
            CommandManager.InvalidateRequerySuggested();
        }
    }
}
