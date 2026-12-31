package billing

import (
	"fmt"
	"net/http"
	alias "example.com/demo/orders"
	. "example.com/demo/auth"
	_ "github.com/lib/pq"
	"example.com/demo/internal/money"
)

// import "example.com/demo/comments/fake"
/* import (
	"example.com/demo/blockcomment/fake"
) */
const fakeImport = `import "example.com/demo/rawstring/fake"`
const fakeQuoted = "import \"example.com/demo/quoted/fake\""

type Invoice struct {
	Session
	ID    string
	Cents money.Cents
}

func (i Invoice) Describe() string {
	_ = http.StatusOK
	_ = alias.Pending
	return fmt.Sprintf("%s:%s:%d", i.ID, i.Session.ID, i.Cents)
}
