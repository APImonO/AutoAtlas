package com.acme.orders

import com.acme.billing.Invoice

fun Order.toInvoice(): Invoice = Invoice(this)
