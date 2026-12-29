package main

import (
	"embed"
	"flag"
	"os"

	"github.com/clmvlt/bananats/internal/app"
	"github.com/clmvlt/bananats/internal/update"
	"github.com/clmvlt/bananats/internal/version"
	"github.com/clmvlt/bananats/pkg/clicontext"
	"github.com/clmvlt/bananats/pkg/logging"
	"github.com/clmvlt/bananats/pkg/ospaths"
	"github.com/gofiber/fiber/v2/log"
	"github.com/wailsapp/wails/v2"
	"github.com/wailsapp/wails/v2/pkg/options"
	"github.com/wailsapp/wails/v2/pkg/options/assetserver"
	"github.com/wailsapp/wails/v2/pkg/options/linux"
	"github.com/wailsapp/wails/v2/pkg/options/mac"
)

//go:embed all:frontend/dist-app
var assets embed.FS

//go:embed build/appicon.png
var icon []byte

var Version string

func main() {

	version.Set(Version)
	update.Finish()

	var logLevel string
	var logsOutput string
	var dbPath string
	var protoSchemasPath string
	var cddlSchemasPath string
	var cliContextsStr string

	flag.StringVar(&logLevel, "log-level", "info", "log level")
	flag.StringVar(&logsOutput, "log-output", "", "log output")
	flag.StringVar(&dbPath, "db-path", "", "path to the database")
	flag.StringVar(&protoSchemasPath, "proto-schemas-path", "", "path to the protobuf schemas directory")
	flag.StringVar(&cddlSchemasPath, "cddl-schemas-path", "", "path to the CDDL schemas directory")
	flag.StringVar(&cliContextsStr, "nats-cli-contexts", "", "path to the CLI contexts dirs to load at startup. Multiple paths can be separated by a comma.")

	flag.Parse()

	if logsOutput == "" {
		lo, err := ospaths.LogsPath()
		if err != nil {
			log.Fatal("error getting logs path: " + err.Error())
		}
		logsOutput = lo
	}

	if dbPath == "" {
		dbp, err := ospaths.DbPath()
		if err != nil {
			log.Fatal("error getting db path: " + err.Error())
		}
		dbPath = dbp
	}

	if protoSchemasPath == "" {
		psp, err := ospaths.ProtoSchemasPath()
		if err != nil {
			log.Fatal("error getting proto schemas path: " + err.Error())
		}
		protoSchemasPath = psp
	}

	if cddlSchemasPath == "" {
		csp, err := ospaths.CddlSchemasPath()
		if err != nil {
			log.Fatal("error getting cddl schemas path: " + err.Error())
		}
		cddlSchemasPath = csp
	}

	logger, err := logging.NewSlogger(logLevel, logsOutput)
	if err != nil {
		log.Fatal("error creating logger: " + err.Error())
	}

	// Create an instance of the app structure
	desktopApp, err := app.NewApp(
		app.WithTarget(app.TargetDesktop),
		app.WithVersion(Version),
		app.WithDb(dbPath),
		app.WithProtoSchemasPath(protoSchemasPath),
		app.WithCddlSchemasPath(cddlSchemasPath),
		app.WithLogger(logger),
		app.WithNatsCliContexts(clicontext.SanitizePaths(cliContextsStr)),
	)
	if err != nil {
		logger.Error(err.Error())
		os.Exit(1)
	}
	// Create application with options
	err = wails.Run(&options.App{
		Title:            "BanaNats",
		WindowStartState: options.Maximised,
		MinWidth:         900,
		MinHeight:        600,
		AssetServer: &assetserver.Options{
			Assets: assets,
		},
		BackgroundColour: &options.RGBA{R: 255, G: 255, B: 255, A: 255},
		OnStartup:        desktopApp.Startup,
		Linux: &linux.Options{
			Icon: icon,
		},
		Mac: &mac.Options{
			About: &mac.AboutInfo{
				Title: "BanaNats",
				Icon:  icon,
			},
		},
	})
	if err != nil {
		logger.Error(err.Error())
	}
}
