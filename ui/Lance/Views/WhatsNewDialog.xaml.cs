using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using Lance.ViewModels;

namespace Lance.Views;

public partial class WhatsNewDialog : UserControl
{
    public WhatsNewDialog()
    {
        InitializeComponent();
    }

    void onLoaded(object sender, RoutedEventArgs e)
    {
        var target = updateButton.Visibility == Visibility.Visible ? updateButton : closeButton;
        DialogFocus.give(this, target);
    }

    void onKey(object sender, KeyEventArgs e)
    {
        if (e.Key != Key.Escape || DataContext is not DialogVm vm) return;
        vm.closeCommand.Execute(null);
        e.Handled = true;
    }
}
