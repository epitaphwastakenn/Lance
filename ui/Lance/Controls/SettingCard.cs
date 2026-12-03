using System.Windows;
using System.Windows.Controls;
using Wpf.Ui.Controls;

namespace Lance.Controls;

public class SettingCard : ContentControl
{
    public static readonly DependencyProperty headerProperty = DependencyProperty.Register(nameof(header), typeof(string), typeof(SettingCard), new PropertyMetadata(""));
    public static readonly DependencyProperty descriptionProperty = DependencyProperty.Register(nameof(description), typeof(string), typeof(SettingCard), new PropertyMetadata(null));
    public static readonly DependencyProperty iconProperty = DependencyProperty.Register(nameof(icon), typeof(SymbolRegular), typeof(SettingCard), new PropertyMetadata(SymbolRegular.Empty));
    public static readonly DependencyProperty footerProperty = DependencyProperty.Register(nameof(footer), typeof(object), typeof(SettingCard), new PropertyMetadata(null));

    public string header
    {
        get => (string)GetValue(headerProperty);
        set => SetValue(headerProperty, value);
    }

    public string? description
    {
        get => (string?)GetValue(descriptionProperty);
        set => SetValue(descriptionProperty, value);
    }

    public SymbolRegular icon
    {
        get => (SymbolRegular)GetValue(iconProperty);
        set => SetValue(iconProperty, value);
    }

    public object? footer
    {
        get => GetValue(footerProperty);
        set => SetValue(footerProperty, value);
    }
}
