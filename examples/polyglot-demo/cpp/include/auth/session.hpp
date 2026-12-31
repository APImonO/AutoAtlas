#pragma once
#include <string>

struct Session {
    std::string user_id;
};

inline Session get_session(const std::string& user_id) {
    return Session{user_id};
}
