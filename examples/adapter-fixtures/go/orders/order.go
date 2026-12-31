package orders

import (
	"strings"

	"example.com/demo/billing"
)

// Pending is referenced through the aliased import in billing.
var Pending = "pending"

type Order struct {
	Invoice billing.Invoice
}

func (o Order) Label() string {
	return strings.TrimSpace(o.Invoice.ID)
}
