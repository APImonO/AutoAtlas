global using System.Linq;
global using static System.Math;

using Acme.Billing;
using Acme.Shared.Tags;
using Acme.Shared.Money;

namespace Acme.Orders;

public class Order
{
    // using Acme.Fake.Comment;
    private const string Fake = "using Acme.Fake.String;";

    public string Describe()
    {
        var invoice = new Invoice();
        var tags = Tags.All;
        return invoice + ":" + tags + ":" + Max(1, 2).ToString() + ":" + Enumerable.Empty<int>().Count() + Money.Zero;
    }
}
