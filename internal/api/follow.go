package api

import (
	"context"
	"errors"
	"strconv"
	"strings"
	"sync"

	"github.com/clmvlt/bananats/internal/ws"
	"github.com/gofiber/fiber/v2"
	"github.com/nats-io/nats.go/jetstream"
)

const (
	// followWindow bounds the sequences read by one request; the client asks for the rest.
	followWindow = 2000
	// followReaders is the number of concurrent reads inside a window.
	followReaders = 16
)

type followResponse struct {
	Messages []ws.NatsMsg `json:"messages"`
	// Next is the sequence to resume from, also once the end is reached.
	Next uint64 `json:"next"`
	Done bool   `json:"done"`
}

// HandleFollowHeader returns the messages of a stream carrying a header value.
// NATS has no index on headers: the stream is read window by window.
func (a *App) HandleFollowHeader(c *fiber.Ctx) error {
	name, value := c.Query("header"), c.Query("value")
	if name == "" {
		return a.logAndFiberError(c, errors.New("header is required"), 422)
	}
	from := uint64(1)
	if text := c.Query("seq_start"); text != "" {
		seq, err := strconv.ParseUint(text, 10, 64)
		if err != nil {
			return a.logAndFiberError(c, err, 422)
		}
		from = max(seq, 1)
	}
	stream, ok, err := a.streamOrFail(c, param(c, "stream_name"))
	if !ok {
		return err
	}
	// the state was read just above, when the stream was looked up
	last := stream.CachedInfo().State.LastSeq
	raw, next, err := followHeader(c.Context(), stream, from, last, name, value)
	if err != nil {
		return a.logAndFiberError(c, err, 500)
	}
	return c.JSON(followResponse{Messages: toNatsMsgs(raw), Next: next, Done: next > last})
}

// followHeader reads one window of messages starting at from, and returns those
// that match, in sequence order, with the sequence following the window.
func followHeader(ctx context.Context, stream jetstream.Stream, from, last uint64, name, value string) ([]*jetstream.RawStreamMsg, uint64, error) {
	if from > last {
		return nil, from, nil
	}
	// a window starts on an existing message, so a gap of any size costs one read
	first, found, err := getNextMsg(ctx, stream, from, ">")
	if err != nil {
		return nil, 0, err
	}
	if !found || first.Sequence > last {
		return nil, last + 1, nil
	}
	start := first.Sequence
	end := min(start+followWindow-1, last)
	step := (end-start)/followReaders + 1

	ctx, cancel := context.WithCancel(ctx)
	defer cancel()
	var wg sync.WaitGroup
	parts := make([][]*jetstream.RawStreamMsg, followReaders)
	errs := make([]error, followReaders)
	for i := range parts {
		lo := start + uint64(i)*step
		if lo > end {
			break
		}
		hi := min(lo+step-1, end)
		wg.Add(1)
		go func() {
			defer wg.Done()
			for seq := lo; seq <= hi; {
				msg, found, err := getNextMsg(ctx, stream, seq, ">")
				if err != nil {
					errs[i] = err
					cancel()
					return
				}
				if !found || msg.Sequence > hi {
					return
				}
				if hasHeader(msg.Header, name, value) {
					parts[i] = append(parts[i], msg)
				}
				seq = msg.Sequence + 1
			}
		}()
	}
	wg.Wait()

	var failure error
	for _, err := range errs {
		// the first failure cancels the other readers: report the cause, not the effect
		if err != nil && (failure == nil || errors.Is(failure, context.Canceled)) {
			failure = err
		}
	}
	if failure != nil {
		return nil, 0, failure
	}
	var matches []*jetstream.RawStreamMsg
	for _, part := range parts {
		matches = append(matches, part...)
	}
	return matches, end + 1, nil
}

// hasHeader ignores the case of the name, which varies between client libraries.
func hasHeader(headers map[string][]string, name, value string) bool {
	for key, values := range headers {
		if !strings.EqualFold(key, name) {
			continue
		}
		for _, v := range values {
			if v == value {
				return true
			}
		}
	}
	return false
}
