using System.ComponentModel;
using System.Windows.Controls;
using Lance.ViewModels;

namespace Lance.Views;

public partial class SettingsPage : UserControl
{
    SettingsViewModel? bound;

    public SettingsPage()
    {
        InitializeComponent();
        DataContextChanged += (_, _) =>
        {
            if (bound is not null) bound.PropertyChanged -= onChanged;
            bound = DataContext as SettingsViewModel;
            if (bound is not null) bound.PropertyChanged += onChanged;
        };
        Unloaded += (_, _) =>
        {
            if (bound is not null) bound.PropertyChanged -= onChanged;
            bound = null;
        };
    }

    void onChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(SettingsViewModel.section)) scroller.ScrollToTop();
    }
}
