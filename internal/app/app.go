package app

import (
	"context"
	"errors"
	"os"

	"github.com/clmvlt/bananats/internal/api"
	"github.com/clmvlt/bananats/pkg/logging"
	"github.com/wailsapp/wails/v2/pkg/runtime"
)

// App struct
type App struct {
	ctx                context.Context
	version            string
	target             Target
	l                  logging.Slogger
	dbPath             string
	protoschemasPath   string
	cddlschemasPath    string
	serverHost         string
	serverPort         string
	natsCliContextDirs []string
}

// NewApp creates a new App application struct
func NewApp(opts ...AppOption) (*App, error) {
	app := &App{
		ctx:              context.Background(),
		target:           TargetDesktop,
		l:                &logging.NullLogger{},
		dbPath:           ":memory:",
		protoschemasPath: "",
		cddlschemasPath:  "",
		serverHost:       "127.0.0.1",
		serverPort:       "31412",
	}
	for _, o := range opts {
		o(app)
	}
	if app.target == "" {
		return nil, errors.New("app target empty")
	}
	if app.l == nil {
		return nil, errors.New("app logger required")
	}
	return app, nil
}

// Startup is called when the app starts. The context is saved
// so we can call the runtime methods
func (a *App) Startup(ctx context.Context) {
	a.ctx = ctx

	a.l.Info("Starting bananats...")
	a.l.Info("Version: " + a.version)
	a.l.Info("database path: " + a.dbPath)

	service, err := api.Setup(a.dbPath, a.protoschemasPath, a.cddlschemasPath, a.l)
	if err != nil {
		a.l.Error("fatal error setting up api service: " + err.Error())
		os.Exit(1)
	}
	server := api.NewServer(a.serverHost, a.serverPort, service, a.l, a.target == TargetDesktop)
	if a.target == TargetDesktop {
		server.EnableUpdates(func() { runtime.Quit(ctx) })
	}

	if len(a.natsCliContextDirs) > 0 {
		for _, path := range a.natsCliContextDirs {
			a.l.Info("importing cli contexts from path: " + path)
			response, err := server.ImportCliContextsFromPath(ctx, path)
			if err != nil {
				a.l.Error("error importing cli contexts from path: " + path + " - " + err.Error())
			}
			// log all imported connection names
			for _, conn := range response.Connections {
				a.l.Info("imported connection: " + conn.Name)
			}
		}
	}

	err = server.Start(ctx)
	if err != nil {
		a.l.Error("fatal error setting up app webserver: " + err.Error())
		os.Exit(1)
	}
}
