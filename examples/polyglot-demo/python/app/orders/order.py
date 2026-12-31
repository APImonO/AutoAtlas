from app.billing.invoice import create_invoice


class Order:
    def __init__(self, order_id: str, user_id: str) -> None:
        self.id = order_id
        self.user_id = user_id


def place_order(order: Order) -> dict:
    return create_invoice(order)
