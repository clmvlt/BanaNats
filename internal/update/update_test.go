package update

import (
	"context"
	"crypto/sha256"
	"fmt"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"testing"

	"github.com/stretchr/testify/require"
)

func TestNewer(t *testing.T) {
	for _, c := range []struct {
		current, latest string
		want            bool
	}{
		{"v1.0.0", "v1.0.1", true},
		{"v1.9.0", "v1.10.0", true},
		{"v1.0.0-beta.1", "v1.0.0", true},
		{"v1.0.0", "v1.0.0", false},
		{"v2.0.0", "v1.0.0", false},
		{"", "v1.0.0", false},
		{"v1.0.0", "", false},
	} {
		got, err := Newer(c.current, c.latest)
		require.NoError(t, err)
		require.Equal(t, c.want, got, "%s -> %s", c.current, c.latest)
	}
	_, err := Newer("banana", "v1.0.0")
	require.Error(t, err)
}

func serve(t *testing.T, sums string) string {
	var srv *httptest.Server
	srv = httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/latest":
			fmt.Fprintf(w, `{"tag_name":"v2.0.0","assets":[
				{"name":"SHA256SUMS","browser_download_url":"%[1]s/sums"},
				{"name":"bananats-v2.0.0-windows-installer.exe","browser_download_url":"%[1]s/installer"},
				{"name":"bananats-v2.0.0-windows-portable.exe","browser_download_url":"%[1]s/portable"}]}`, srv.URL)
		case "/sums":
			fmt.Fprint(w, sums)
		case "/portable":
			fmt.Fprint(w, "new")
		default:
			http.NotFound(w, r)
		}
	}))
	t.Cleanup(srv.Close)
	return srv.URL
}

func TestDownload(t *testing.T) {
	ctx, dest := context.Background(), filepath.Join(t.TempDir(), "app.exe.new")
	const name = "bananats-v2.0.0-windows-portable.exe"

	r, err := latest(ctx, serve(t, fmt.Sprintf("%x  other.exe\n%x  %s\n", sha256.Sum256(nil), sha256.Sum256([]byte("new")), name))+"/latest")
	require.NoError(t, err)
	require.Equal(t, "v2.0.0", r.TagName)
	require.NoError(t, r.download(ctx, portableSuffix, dest))
	content, err := os.ReadFile(dest)
	require.NoError(t, err)
	require.Equal(t, "new", string(content))

	// a file that does not match, or has no checksum, is not kept
	for _, sums := range []string{fmt.Sprintf("%x  %s\n", sha256.Sum256([]byte("old")), name), ""} {
		r, err = latest(ctx, serve(t, sums)+"/latest")
		require.NoError(t, err)
		_ = os.Remove(dest)
		require.Error(t, r.download(ctx, portableSuffix, dest))
		require.NoFileExists(t, dest)
	}
}

func TestLatestWithoutRelease(t *testing.T) {
	r, err := latest(context.Background(), serve(t, "")+"/nothing")
	require.NoError(t, err)
	require.Empty(t, r.TagName)
}

func TestReplace(t *testing.T) {
	exe := filepath.Join(t.TempDir(), "app.exe")
	require.NoError(t, os.WriteFile(exe, []byte("old"), 0o755))
	require.Error(t, replace(exe, exe+".new"))
	content, _ := os.ReadFile(exe)
	require.Equal(t, "old", string(content), "a failed update keeps the app")

	require.NoError(t, os.WriteFile(exe+".new", []byte("new"), 0o755))
	require.NoError(t, replace(exe, exe+".new"))
	content, _ = os.ReadFile(exe)
	require.Equal(t, "new", string(content))
}
