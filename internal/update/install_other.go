//go:build !windows

package update

import (
	"context"
	"errors"
)

// Supported tells whether Install works on this system.
const Supported = false

func Install(context.Context, Release) error {
	return errors.New("updates are only installed on Windows")
}

func Finish() {}
