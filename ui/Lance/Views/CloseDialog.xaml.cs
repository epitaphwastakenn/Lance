using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using Lance.ViewModels;

namespace Lance.Views;

public partial class CloseDialog : UserControl
{
    public CloseDialog()
    {
        InitializeComponent();
    }

    void onLoaded(object sender, RoutedEventArgs e)
    {
        DialogFocus.give(this, trayButton);
    }

    void onKey(object sender, KeyEventArgs e)
    {
        if (e.Key != Key.Escape || DataContext is not DialogVm vm) return;
        vm.closeCommand.Execute(null);
        e.Handled = true;
    }
}
