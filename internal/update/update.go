// Package update finds, checks and installs the releases published on GitHub.
package update

import (
	"bufio"
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"time"

	"github.com/Masterminds/semver/v3"
)

const latestURL = "https://api.github.com/repos/clmvlt/BanaNats/releases/latest"

// Names given to the files by .github/workflows/release.yml.
const (
	checksumsName   = "SHA256SUMS"
	installerSuffix = "-windows-installer.exe"
	portableSuffix  = "-windows-portable.exe"
)

type Asset struct {
	Name string `json:"name"`
	URL  string `json:"browser_download_url"`
}

type Release struct {
	TagName string  `json:"tag_name"`
	Assets  []Asset `json:"assets"`
}

// Latest returns the last stable release, or an empty one when nothing is published yet.
func Latest(ctx context.Context) (Release, error) { return latest(ctx, latestURL) }

func latest(ctx context.Context, url string) (Release, error) {
	ctx, cancel := context.WithTimeout(ctx, 10*time.Second)
	defer cancel()
	resp, err := fetch(ctx, url)
	if err != nil {
		return Release{}, err
	}
	defer resp.Body.Close()
	if resp.StatusCode == http.StatusNotFound {
		return Release{}, nil
	}
	if resp.StatusCode != http.StatusOK {
		return Release{}, fmt.Errorf("unexpected status: %s", resp.Status)
	}
	var release Release
	err = json.NewDecoder(resp.Body).Decode(&release)
	return release, err
}

// Newer tells whether latest comes after current. A development build has no
// version, and is never replaced.
func Newer(current, latest string) (bool, error) {
	if current == "" || latest == "" {
		return false, nil
	}
	c, err := semver.NewVersion(current)
	if err != nil {
		return false, fmt.Errorf("invalid version %q: %w", current, err)
	}
	l, err := semver.NewVersion(latest)
	if err != nil {
		return false, fmt.Errorf("invalid version %q: %w", latest, err)
	}
	return c.LessThan(l), nil
}

// download writes the asset with this suffix to dest, and keeps it only if it
// matches the checksum published with the release.
func (r Release) download(ctx context.Context, suffix, dest string) (err error) {
	var file, sums Asset
	for _, a := range r.Assets {
		if a.Name == checksumsName {
			sums = a
		} else if strings.HasSuffix(a.Name, suffix) {
			file = a
		}
	}
	if file.URL == "" || sums.URL == "" {
		return fmt.Errorf("release %s has no file for this app", r.TagName)
	}
	expected, err := checksum(ctx, sums.URL, file.Name)
	if err != nil {
		return err
	}

	resp, err := fetch(ctx, file.URL)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return fmt.Errorf("unexpected status: %s", resp.Status)
	}
	out, err := os.Create(dest)
	if err != nil {
		return err
	}
	defer func() {
		err = errors.Join(err, out.Close())
		if err != nil {
			_ = os.Remove(dest)
		}
	}()
	hash := sha256.New()
	if _, err = io.Copy(io.MultiWriter(out, hash), resp.Body); err != nil {
		return err
	}
	if hex.EncodeToString(hash.Sum(nil)) != expected {
		return fmt.Errorf("checksum mismatch for %s", file.Name)
	}
	return nil
}

func checksum(ctx context.Context, url, name string) (string, error) {
	resp, err := fetch(ctx, url)
	if err != nil {
		return "", err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return "", fmt.Errorf("unexpected status: %s", resp.Status)
	}
	lines := bufio.NewScanner(resp.Body)
	for lines.Scan() {
		// "<sha256>  <name>", or "<sha256> *<name>" in binary mode
		fields := strings.Fields(lines.Text())
		if len(fields) == 2 && strings.TrimPrefix(fields[1], "*") == name {
			return strings.ToLower(fields[0]), nil
		}
	}
	if err := lines.Err(); err != nil {
		return "", err
	}
	return "", fmt.Errorf("no checksum for %s", name)
}

func fetch(ctx context.Context, url string) (*http.Response, error) {
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, url, nil)
	if err != nil {
		return nil, err
	}
	return http.DefaultClient.Do(req)
}

// replace puts next in the place of exe. Windows lets a running executable be
// renamed, not overwritten: the old one is deleted at the next start.
func replace(exe, next string) error {
	old := exe + ".old"
	if err := os.Remove(old); err != nil && !errors.Is(err, os.ErrNotExist) {
		return err
	}
	if err := os.Rename(exe, old); err != nil {
		return err
	}
	if err := os.Rename(next, exe); err != nil {
		return errors.Join(err, os.Rename(old, exe))
	}
	return nil
}

// installed tells whether exe was put there by the installer.
func installed(exe string) bool {
	_, err := os.Stat(filepath.Join(filepath.Dir(exe), "uninstall.exe"))
	return err == nil
}
