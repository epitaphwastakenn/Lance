using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;

namespace Lance.Views;

public partial class RenameDialog : UserControl
{
    public RenameDialog()
    {
        InitializeComponent();
    }

    void onLoaded(object sender, RoutedEventArgs e)
    {
        box.Focus();
        Keyboard.Focus(box);
        box.SelectAll();
    }
}
