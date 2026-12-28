package connection

import (
	"github.com/nats-io/nats.go"
	"github.com/nats-io/nkeys"
	"sync"
)

type Conn interface {
	Close()
}

type Pool[T Conn] interface {
	Get(id string) (T, error)
	Refresh(id string) error
	Purge()
}

// ConnPool keeps one live connection per stored connection.
// Connecting can take seconds on an unreachable server, so it happens under the
// lock of that connection only: the others stay usable meanwhile.
type ConnPool[T Conn] struct {
	m       sync.Mutex
	entries map[string]*poolEntry[T]
	repo    ConnRepo
	build   func(connection *Connection) (T, error)
}

type poolEntry[T Conn] struct {
	m    sync.Mutex
	conn T
	live bool
}

func (e *poolEntry[T]) close() {
	if e.live {
		e.conn.Close()
		e.live = false
	}
}

func NewConnPool[T Conn](repo ConnRepo, builder ConnBuilder[T]) *ConnPool[T] {
	return &ConnPool[T]{
		entries: make(map[string]*poolEntry[T]),
		repo:    repo,
		build:   builder,
	}
}

func NewNatsConnPool(repo ConnRepo) *ConnPool[*NatsConn] {
	return NewConnPool[*NatsConn](repo, NatsBuilder)
}

func (p *ConnPool[T]) entry(id string) *poolEntry[T] {
	p.m.Lock()
	defer p.m.Unlock()
	e, ok := p.entries[id]
	if !ok {
		e = &poolEntry[T]{}
		p.entries[id] = e
	}
	return e
}

func (p *ConnPool[T]) Get(id string) (T, error) {
	e := p.entry(id)
	e.m.Lock()
	defer e.m.Unlock()
	if !e.live {
		if err := p.connect(id, e); err != nil {
			var none T
			return none, err
		}
	}
	return e.conn, nil
}

func (p *ConnPool[T]) Refresh(id string) error {
	e := p.entry(id)
	e.m.Lock()
	defer e.m.Unlock()
	return p.connect(id, e)
}

// Purge closes the connections that are no longer stored.
func (p *ConnPool[T]) Purge() {
	p.m.Lock()
	removed := make([]*poolEntry[T], 0)
	for id, e := range p.entries {
		if _, err := p.repo.GetById(id); err != nil {
			removed = append(removed, e)
			delete(p.entries, id)
		}
	}
	p.m.Unlock()
	for _, e := range removed {
		// one still connecting is closed once done, without holding up the caller
		go func() {
			e.m.Lock()
			defer e.m.Unlock()
			e.close()
		}()
	}
}

// connect replaces the connection of e, whose lock must be held.
func (p *ConnPool[T]) connect(id string, e *poolEntry[T]) error {
	c, err := p.repo.GetById(id)
	if err != nil {
		return err
	}
	e.close()
	conn, err := p.build(c)
	if err != nil {
		return err
	}
	e.conn, e.live = conn, true
	return nil
}

func appendTLSAuthOptions(connection *Connection, options []nats.Option) []nats.Option {
	if connection.TLSAuth.Enabled {
		if connection.TLSAuth.CertPath != "" && connection.TLSAuth.KeyPath != "" {
			options = append(options, nats.ClientCert(connection.TLSAuth.CertPath, connection.TLSAuth.KeyPath))
		}
		if connection.TLSAuth.CaPath != "" {
			options = append(options, nats.RootCAs(connection.TLSAuth.CaPath))
		}
	}
	if connection.TLSAuth.HandshakeFirst {
		options = append(options, nats.TLSHandshakeFirst())
	}
	return options
}

func appendInboxPrefixOption(connection *Connection, options []nats.Option) []nats.Option {
	if connection.InboxPrefix != "" {
		options = append(options, nats.CustomInboxPrefix(connection.InboxPrefix))
	}
	return options
}

func buildNkeyOption(activeAuth *Auth) nats.Option {
	nKeyOption := nats.Nkey(
		activeAuth.Username,
		func(b []byte) ([]byte, error) {
			sk, err := nkeys.FromSeed([]byte(activeAuth.NKeySeed))
			if err != nil {
				return nil, err
			}
			return sk.Sign(b)
		},
	)
	return nKeyOption
}

func buildJwtBearerOption(activeAuth *Auth) nats.Option {
	jwtOption := nats.UserJWT(
		func() (string, error) { return activeAuth.Jwt, nil },
		func([]byte) ([]byte, error) { return []byte{}, nil },
	)
	return jwtOption
}
