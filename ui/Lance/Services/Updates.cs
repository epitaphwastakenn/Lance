namespace Lance.Services;

public sealed class AvailableUpdate
{
    public string version { get; init; } = "";
    public DateOnly? date { get; init; }
    public string notes { get; init; } = "";
}

public interface IUpdateSource
{
    AvailableUpdate? available { get; }
    event Action? availableChanged;
    Task install();
}
