package tests

import (
	"context"
	"net"
	"net/http"
	"strconv"

	"github.com/clmvlt/bananats/internal/api"
	"github.com/clmvlt/bananats/pkg/logging"
	"github.com/clmvlt/bananats/pkg/testserver"
	"github.com/gavv/httpexpect/v2"
	"github.com/nats-io/nats-server/v2/server"
	"github.com/nats-io/nats.go"
	"github.com/nats-io/nats.go/jetstream"
	"github.com/stretchr/testify/suite"
)

type ApiTestSuite struct {
	suite.Suite
	ctx                 context.Context
	NatsServer          *server.Server
	ApiService          *api.Service
	ApiServer           *api.App
	apiServerPort       string
	ApiServerCancelFunc context.CancelFunc
	natsServerOpts      *server.Options
	testServer          *testserver.TestServer
	e                   *httpexpect.Expect
	nc                  *nats.Conn
	js                  jetstream.JetStream
}

func (s *ApiTestSuite) SetupSuite() {
}

func (s *ApiTestSuite) SetupTest() {
	s.ctx = context.Background()
	s.apiServerPort = s.freePort()
	s.e = s.newE()
	s.startNatsServer()
	s.startApiServer()
	s.connectNatsClient()
}

func (s *ApiTestSuite) freePort() string {
	l, err := net.Listen("tcp", "127.0.0.1:0")
	s.Require().NoError(err)
	defer l.Close()
	return strconv.Itoa(l.Addr().(*net.TCPAddr).Port)
}

func (s *ApiTestSuite) connectNatsClient() {
	nc, err := nats.Connect(s.NatsServer.Addr().String())
	s.NoError(err)
	s.nc = nc
	js, err := jetstream.New(nc)
	s.NoError(err)
	s.js = js
}

func (s *ApiTestSuite) stopApiServer() {
	if s.ApiServerCancelFunc != nil {
		s.ApiServerCancelFunc()
		s.ApiServerCancelFunc = nil
	}
}

func (s *ApiTestSuite) startApiServer(opts ...api.Option) {
	s.stopApiServer()
	mockedLogger := &logging.NullLogger{}
	s.ApiService = s.newService(opts...)
	s.ApiServer = api.NewServer("127.0.0.1", s.apiServerPort, s.ApiService, mockedLogger, false)
	ctx, cancel := context.WithCancel(context.Background())
	s.ApiServerCancelFunc = cancel
	go func() {
		err := s.ApiServer.Start(ctx)
		s.NoError(err)
	}()
	s.e.GET("/health").WithMaxRetries(5).WithRetryPolicy(httpexpect.RetryAllErrors).Expect().Status(http.StatusOK)
}

func (s *ApiTestSuite) defaultApiOptions() []api.Option {
	return []api.Option{
		api.WithDBPath(":memory:"),
		api.WithProtoSchemasPath("./protoschemas/default"),
		api.WithCddlSchemasPath("./cddlschemas/default"),
		api.WithLogger(&logging.NullLogger{}),
	}
}

func (s *ApiTestSuite) newService(opts ...api.Option) *api.Service {
	service, err := api.New(append(s.defaultApiOptions(), opts...)...)
	s.Require().NoError(err)
	return service
}

// stopNatsServer shuts down the NATS test server if one is running.
func (s *ApiTestSuite) stopNatsServer() {
	if s.testServer != nil {
		s.testServer.TearDown()
	}
	if s.nc != nil {
		s.nc.Close()
		s.nc = nil
	}
	s.NatsServer = nil
}

// startNatsServer stops any running NATS server, then starts one with suite defaults
// plus any extra opts (e.g. WithTLS).
func (s *ApiTestSuite) startNatsServer(opts ...testserver.Option) {
	s.stopNatsServer()
	base := []testserver.Option{
		testserver.WithDefaultAccount(),
		testserver.WithSysAccount("sys"),
	}
	s.testServer = testserver.Build(append(base, opts...)...)
	s.natsServerOpts = s.testServer.Options
	natsServer, _, err := s.testServer.Run()
	s.NoError(err)
	s.NatsServer = natsServer
	s.natsServerOpts.Port = natsServer.Addr().(*net.TCPAddr).Port
}

func (s *ApiTestSuite) newExpect(baseURL string) *httpexpect.Expect {
	return httpexpect.Default(s.T(), baseURL).Builder(func(req *httpexpect.Request) {
		req.WithHeader("Content-Type", "application/json")
	})
}

func (s *ApiTestSuite) newE() *httpexpect.Expect {
	return s.newExpect(s.apiHost())
}

func (s *ApiTestSuite) TearDownTest() {
	s.stopNatsServer()
	s.testServer = nil
	s.natsServerOpts = nil
	s.stopApiServer()
}

func (s *ApiTestSuite) ws(path, query string) *httpexpect.Websocket {
	return s.newE().GET(path).WithQueryString(query).WithWebsocketUpgrade().
		Expect().Status(http.StatusSwitchingProtocols).
		Websocket()
}

func (s *ApiTestSuite) apiHost() string {
	return "http://127.0.0.1:" + s.apiServerPort
}
