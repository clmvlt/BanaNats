package api

import (
	"errors"
	"net/http"
	"time"

	"github.com/clmvlt/bananats/internal/update"
	"github.com/clmvlt/bananats/internal/version"
	"github.com/gofiber/fiber/v2"
)

type About struct {
	CurrentVersion string `json:"current_version"`
	LatestVersion  string `json:"latest_version"`
	ShouldUpdate   bool   `json:"should_update"`
	// CanInstall is false in a browser, and where the app cannot replace itself.
	CanInstall bool `json:"can_install"`
}

func (a *App) handleAbout(c *fiber.Ctx) error {
	about := About{CurrentVersion: version.Get(), CanInstall: a.quit != nil && update.Supported}
	release, err := update.Latest(c.Context())
	if err == nil {
		about.LatestVersion = release.TagName
		about.ShouldUpdate, err = update.Newer(about.CurrentVersion, release.TagName)
	}
	if err != nil {
		a.l.Error("error when checking for updates", "error", err.Error())
	}
	return c.JSON(about)
}

// EnableUpdates lets the app install a new version of itself. quit closes the
// app, so that the new version can take its place.
func (a *App) EnableUpdates(quit func()) {
	a.quit = quit
}

func (a *App) handleUpdate(c *fiber.Ctx) error {
	if a.quit == nil || !update.Supported {
		return c.Status(http.StatusForbidden).JSON(NewError("updates are not available here"))
	}
	if !a.updating.TryLock() {
		return c.Status(http.StatusConflict).JSON(NewError("an update is already running"))
	}
	// stays locked after a success: the app is about to close
	if err := a.installLatest(); err != nil {
		a.updating.Unlock()
		a.l.Error("error when updating", "error", err.Error())
		return c.Status(http.StatusInternalServerError).JSON(NewError(err.Error()))
	}
	// leaves the time to answer
	time.AfterFunc(500*time.Millisecond, a.quit)
	return c.SendStatus(http.StatusOK)
}

func (a *App) installLatest() error {
	release, err := update.Latest(a.ctx)
	if err != nil {
		return err
	}
	newer, err := update.Newer(version.Get(), release.TagName)
	if err != nil {
		return err
	}
	if !newer {
		return errors.New("no newer version")
	}
	a.l.Info("updating to " + release.TagName)
	return update.Install(a.ctx, release)
}
