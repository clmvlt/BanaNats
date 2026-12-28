package api

import (
	"path/filepath"

	"github.com/clmvlt/bananats/internal/connection"
	"github.com/clmvlt/bananats/internal/metrics"
	"github.com/clmvlt/bananats/internal/schemas/cddlschema"
	"github.com/clmvlt/bananats/internal/schemas/protoschema"
	"github.com/clmvlt/bananats/internal/ws"
	"github.com/clmvlt/bananats/pkg/clicontext"
	"github.com/clmvlt/bananats/pkg/logging"
)

type Service struct {
	ConnRepo         connection.ConnRepo
	ConnPool         connection.Pool[*connection.NatsConn]
	ProtoRepo        protoschema.ProtoRepo
	CddlRepo         cddlschema.CddlRepo
	CliConnImporter  clicontext.Importer[clicontext.ImportedContextEntry]
	MetricsCollector metrics.MetricsCollector
	Hub              ws.IHub
	l                logging.Slogger
}

func New(opts ...Option) (*Service, error) {
	cfg, err := newConfig(opts...)
	if err != nil {
		return nil, err
	}

	store, err := cfg.openStore()
	if err != nil {
		return nil, err
	}
	connRepo := connection.NewDocStoreConnRepo(store)
	connPool := connection.NewConnPool(connRepo, cfg.connBuilder())

	protoRepo, err := newProtoRepo(cfg.protoschemasPath)
	if err != nil {
		return nil, err
	}
	cddlRepo, err := newCddlRepo(cfg.cddlschemasPath, cfg.logger)
	if err != nil {
		return nil, err
	}

	metricsCollector := metrics.NewCollector(connRepo, cfg.connBuilder())
	return &Service{
		ConnRepo:         connRepo,
		ConnPool:         connPool,
		ProtoRepo:        protoRepo,
		CddlRepo:         cddlRepo,
		CliConnImporter:  clicontext.NewImporter(cfg.logger),
		MetricsCollector: metricsCollector,
		Hub:              ws.NewNatsHub(connPool, metricsCollector, cfg.logger),
		l:                cfg.logger,
	}, nil
}

func newProtoRepo(path string) (protoschema.ProtoRepo, error) {
	dir, err := filepath.Abs(path)
	if err != nil {
		return nil, err
	}
	return protoschema.NewFileSystemProtoRepo(dir)
}

func newCddlRepo(path string, logger logging.Slogger) (cddlschema.CddlRepo, error) {
	dir, err := filepath.Abs(path)
	if err != nil {
		return nil, err
	}
	return cddlschema.NewFileSystemCddlRepo(dir, logger)
}

func Setup(dbPath, protoschemasPath, cddlschemasPath string, logger logging.Slogger) (*Service, error) {
	return New(
		WithDBPath(dbPath),
		WithProtoSchemasPath(protoschemasPath),
		WithCddlSchemasPath(cddlschemasPath),
		WithLogger(logger),
	)
}
