using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;

namespace Lance.Views;

public partial class ClipsPage : UserControl
{
    public ClipsPage()
    {
        InitializeComponent();
    }

    void onMore(object sender, RoutedEventArgs e)
    {
        if (sender is not Button b || b.ContextMenu is not ContextMenu menu) return;
        menu.PlacementTarget = b;
        menu.Placement = PlacementMode.Bottom;
        menu.IsOpen = true;
        e.Handled = true;
    }
}
