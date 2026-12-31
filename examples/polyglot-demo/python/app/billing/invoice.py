from app.auth.session import get_session
from app.orders.order import Order


def create_invoice(order: Order) -> dict:
    return {"order_id": order.id, "session": get_session(order.user_id)}
