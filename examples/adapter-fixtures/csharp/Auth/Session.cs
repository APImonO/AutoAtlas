namespace Acme.Auth;

using System.Diagnostics;
using static System.String;

public class Session
{
    public string Name { get; }

    public Session(string name)
    {
        Name = name;
        Debug.Assert(name != null);
    }

    public static string Normalize(string value) => IsNullOrEmpty(value) ? "anonymous" : value.Trim();
}
