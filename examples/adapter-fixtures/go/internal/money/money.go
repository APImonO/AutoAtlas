package money

import "errors"

type Cents int64

var ErrNegative = errors.New("negative amount")
