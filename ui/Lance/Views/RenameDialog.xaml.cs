using System.Windows;
using System.Windows.Controls;

namespace Lance.Views;

public partial class RenameDialog : UserControl
{
    public RenameDialog()
    {
        InitializeComponent();
    }

    void onLoaded(object sender, RoutedEventArgs e)
    {
        DialogFocus.give(this, box, box.SelectAll);
    }
}
