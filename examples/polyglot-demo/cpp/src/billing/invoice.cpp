#include "invoice.hpp"
#include "auth/session.hpp"

int invoice_user_count(const Session& session) {
    return session.user_id.empty() ? 0 : 1;
}
