using System;
using System.Collections.Generic;
using Acme.Orders;
using static Acme.Auth.Session;
using Acme.Utils;
using Newtonsoft.Json;
using BillingOrder = Acme.Orders.Order;
using global::Acme.Auth;

namespace Acme.Billing
{
    public class Invoice
    {
        // using Acme.Fake.Comment;
        /* using Acme.Fake.BlockComment; */
        private const string Fake = "using Acme.Fake.String;";
        private const string FakeRaw = @"using Acme.Fake.Verbatim;";

        public string Describe()
        {
            using (var stream = new System.IO.MemoryStream())
            using var another = new System.IO.MemoryStream();
            var map = new Dictionary<string, int>();
            var payload = JsonConvert.SerializeObject(map);
            var order = new BillingOrder();
            var session = new Session("demo");
            return order + ":" + session + ":" + payload + stream.Length + another.Length;
        }
    }
}
