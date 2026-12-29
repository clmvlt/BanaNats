package api

import (
	"context"
	"log/slog"
	"net"
	"net/url"
	"strings"
	"sync"

	"github.com/clmvlt/bananats/pkg/logging"
	"github.com/gofiber/contrib/websocket"
	"github.com/gofiber/fiber/v2"
	"github.com/gofiber/fiber/v2/middleware/compress"
	"github.com/gofiber/fiber/v2/middleware/cors"
	slogfiber "github.com/samber/slog-fiber"
)

// maxUploadBytes bounds a request body, and so the size of an uploaded object.
const maxUploadBytes = 512 * 1024 * 1024

type App struct {
	*fiber.App
	l    logging.Slogger
	Host string
	Port string
	svc  *Service
	ctx  context.Context
	// quit closes the desktop app, see EnableUpdates
	quit     func()
	updating sync.Mutex
}

func NewServer(host, port string, svc *Service, l logging.Slogger, isDesktop bool) *App {

	app := &App{
		App: fiber.New(
			fiber.Config{
				BodyLimit: maxUploadBytes,
			}),
		Host: host,
		Port: port,
		svc:  svc,
		l:    l,
	}
	sLog, ok := l.(*slog.Logger)
	if ok {
		app.Use(slogfiber.New(sLog))
	}
	app.Use(compress.New(compress.Config{
		Level: compress.LevelDefault,
	}))

	// CORS only hides responses: a foreign page could still send requests, and
	// websockets ignore it altogether. Foreign origins are refused up front.
	app.Use(func(c *fiber.Ctx) error {
		if isLoopback(host) && !isLoopback(hostname(c.Get(fiber.HeaderHost))) {
			// a foreign domain resolving to this machine (DNS rebinding)
			return c.Status(fiber.StatusForbidden).JSON(NewError("host not allowed"))
		}
		if !originAllowed(c.Get(fiber.HeaderOrigin), c.Get(fiber.HeaderHost), isDesktop) {
			return c.Status(fiber.StatusForbidden).JSON(NewError("origin not allowed"))
		}
		return c.Next()
	})
	app.Use(cors.New(cors.Config{
		// the origin has already been checked by the middleware above
		AllowOriginsFunc: func(string) bool { return true },
		AllowHeaders:     "Origin, Content-Type, Accept",
	}))
	app.registerHandlers()
	return app
}

func hostname(hostport string) string {
	if host, _, err := net.SplitHostPort(hostport); err == nil {
		return host
	}
	return strings.Trim(hostport, "[]")
}

func isLoopback(host string) bool {
	ip := net.ParseIP(host)
	return host == "localhost" || (ip != nil && ip.IsLoopback())
}

// originAllowed tells whether a browser page may talk to the API.
// Requests without an Origin header do not come from a foreign page.
func originAllowed(origin, host string, isDesktop bool) bool {
	if origin == "" {
		return true
	}
	u, err := url.Parse(origin)
	if err != nil {
		return false
	}
	if u.Host != "" && u.Host == host {
		return true
	}
	switch u.Hostname() {
	case "wails", "wails.localhost":
		return isDesktop
	case "localhost", "127.0.0.1":
		// vite dev server, and the wails dev server proxying it
		return u.Port() == "5173" || (isDesktop && u.Port() == "34115")
	}
	return false
}

func (a *App) registerHandlers() {

	a.Get("/health", a.handleHealth)

	a.Get("/api/about", a.handleAbout)
	a.Post("/api/update", a.handleUpdate)

	a.Get("/api/connection", a.HandleIndexConnections)
	a.Get("/api/connection/:id", a.HandleGetConnection)
	a.Post("/api/connection", a.HandleSaveConnection)
	a.Post("/api/connection/:id", a.HandleSaveConnection)
	a.Delete("/api/connection/:id", a.HandleDeleteConnection)

	a.Post("/api/connection/import/nats-cli", a.HandleImportCliContextsFromPath)

	a.Get("/api/connection/:id/messages/subscription", a.HandleIndexSubscriptions)
	a.Post("/api/connection/:id/messages/subscription", a.HandleUpdateSubscriptions)

	a.Post("/api/connection/:id/messages/publish", a.HandlePublish)
	a.Post("/api/connection/:id/request", a.HandleRequest)

	a.Get("/api/connection/:connection_id/stream", a.HandleIndexStreams)
	a.Get("/api/connection/:connection_id/stream/:stream_name", a.HandleShowStream)
	a.Post("/api/connection/:connection_id/stream", a.HandleCreateStream)
	a.Post("/api/connection/:connection_id/stream/:stream_name", a.HandleUpdateStream)
	a.Delete("/api/connection/:connection_id/stream/:stream_name", a.HandleDeleteStream)
	a.Post("/api/connection/:connection_id/stream/:stream_name/purge", a.HandlePurgeStream)

	a.Get("/api/connection/:connection_id/stream/:stream_name/consumer", a.HandleIndexStreamConsumers)
	a.Get("/api/connection/:connection_id/stream/:stream_name/consumer/:consumer_name", a.handleShowStreamConsumer)
	a.Post("/api/connection/:connection_id/stream/:stream_name/consumer", a.handleCreateStreamConsumer)
	a.Post("/api/connection/:connection_id/stream/:stream_name/consumer/:consumer_name", a.handleUpdateStreamConsumer)
	a.Delete("/api/connection/:connection_id/stream/:stream_name/consumer/:consumer_name", a.handleDeleteStreamConsumer)
	a.Post("/api/connection/:connection_id/stream/:stream_name/consumer/:consumer_name/pause_resume", a.handlePauseAndResumeConsumer)

	a.Get("/api/connection/:connection_id/stream/:stream_name/messages", a.HandleIndexStreamMessages)
	a.Get("/api/connection/:connection_id/stream/:stream_name/messages/follow", a.HandleFollowHeader)
	a.Delete("/api/connection/:connection_id/stream/:stream_name/messages/:seq", a.HandleDeleteStreamMessage)
	a.Post("/api/connection/:connection_id/stream/:stream_name/messages/delete", a.HandleDeleteStreamMessages)

	a.Get("/api/connection/:connection_id/kv", a.HandleIndexBuckets)
	a.Get("/api/connection/:connection_id/kv/:bucket", a.HandleShowBucket)
	a.Post("/api/connection/:connection_id/kv", a.HandleCreateBucket)
	a.Post("/api/connection/:connection_id/kv/:bucket", a.HandleUpdateBucket)
	a.Delete("/api/connection/:connection_id/kv/:bucket", a.HandleDeleteBucket)
	a.Post("/api/connection/:connection_id/kv/:bucket/purge_deleted", a.HandlePurgeDeletedKeys)

	a.Get("/api/connection/:connection_id/kv/:bucket/key", a.HandleIndexKeys)
	a.Get("/api/connection/:connection_id/kv/:bucket/key/:key", a.HandleShowKey)
	a.Post("/api/connection/:connection_id/kv/:bucket/key/:key", a.HandlePutKey)
	a.Delete("/api/connection/:connection_id/kv/:bucket/key/:key", a.HandleDeleteKey)
	a.Post("/api/connection/:connection_id/kv/:bucket/key/:key/purge", a.HandlePurgeKey)

	a.Get("/api/connection/:connection_id/obj", a.HandleIndexObjStores)
	a.Get("/api/connection/:connection_id/obj/:bucket", a.HandleShowObjStore)
	a.Post("/api/connection/:connection_id/obj", a.HandleCreateObjStore)
	a.Post("/api/connection/:connection_id/obj/:bucket", a.HandleUpdateObjStore)
	a.Delete("/api/connection/:connection_id/obj/:bucket", a.HandleDeleteObjStore)
	a.Get("/api/connection/:connection_id/obj/:bucket/object", a.HandleListObjInfos)
	a.Get("/api/connection/:connection_id/obj/:bucket/object/:object", a.HandleGetObjInfo)
	a.Get("/api/connection/:connection_id/obj/:bucket/object/:object/content", a.HandleDownloadObj)
	a.Post("/api/connection/:connection_id/obj/:bucket/object/:object", a.HandleUpdateObjInfo)
	a.Post("/api/connection/:connection_id/obj/:bucket/object/:object/content", a.HandleUploadObj)
	a.Delete("/api/connection/:connection_id/obj/:bucket/object/:object", a.DeleteObj)

	// Proto schema read-only routes (schemas are loaded from filesystem)
	a.Get("/api/proto", a.HandleIndexProtoSchemas)
	a.Get("/api/proto/:id", a.HandleGetProtoSchema)
	a.Get("/api/proto/:id/content", a.HandleServeProtoContent)

	// CDDL schema read-only routes (schemas are loaded from filesystem)
	a.Get("/api/cddl", a.HandleIndexCddlSchemas)
	a.Get("/api/cddl/:id", a.HandleGetCddlSchema)
	a.Get("/api/cddl/:id/content", a.HandleServeCddlContent)

	a.Use("/ws", func(c *fiber.Ctx) error {
		if websocket.IsWebSocketUpgrade(c) {
			c.Locals("allowed", true)
			return c.Next()
		}
		return fiber.ErrUpgradeRequired
	})
	a.Get("/ws/sub", websocket.New(a.HandleWsSub))

	a.Static("/", "./frontend/dist")
	a.Static("/*", "./frontend/dist/index.html")

}

func (a *App) Start(ctx context.Context) error {
	a.ctx = ctx
	go func() {
		select {
		case <-ctx.Done():
			_ = a.Shutdown()
		}
	}()
	return a.Listen(net.JoinHostPort(a.Host, a.Port))
}

func (a *App) handleHealth(c *fiber.Ctx) error {
	return c.SendStatus(200)
}
