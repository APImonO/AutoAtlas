package com.acme.orders;

import com.acme.billing.Invoice;

public class Order {
    public final String id;
    public final String userId;

    public Order(String id, String userId) {
        this.id = id;
        this.userId = userId;
    }

    public Invoice invoice() {
        return new Invoice(this);
    }
}
