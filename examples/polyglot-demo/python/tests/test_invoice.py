from app.billing.invoice import create_invoice


def test_create_invoice() -> None:
    result = create_invoice({"id": "o1", "user_id": "u1"})
    assert result["order_id"] == "o1"
