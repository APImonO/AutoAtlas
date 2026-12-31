package auth

import "fmt"

// Session is a tiny value used by the adapter demo.
type Session struct {
	ID string
}

func NewSession(id string) Session {
	_ = fmt.Sprintf("session:%s", id)
	return Session{ID: id}
}
