package com.acme.billing;

import com.acme.auth.Session;
import com.acme.orders.Order;

public class Invoice {
    public final String orderId;

    public Invoice(Order order) {
        this.orderId = order.id;
        Session session = new Session(order.userId);
        if (session == null) throw new IllegalStateException();
    }
}
