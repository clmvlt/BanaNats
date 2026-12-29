package update

import (
	"context"
	"os"
	"os/exec"
	"path/filepath"
	"strconv"
	"time"

	"golang.org/x/sys/windows"
)

// Supported tells whether Install works on this system.
const Supported = true

// waitEnv holds the process a new version waits for before it starts: both use
// the same port and the same database.
const waitEnv = "BANANATS_WAIT_PID"

// Install downloads the release and starts it. The caller must then quit.
func Install(ctx context.Context, r Release) error {
	ctx, cancel := context.WithTimeout(ctx, 15*time.Minute)
	defer cancel()
	exe, err := os.Executable()
	if err != nil {
		return err
	}
	if installed(exe) {
		return runInstaller(ctx, r, filepath.Dir(exe))
	}

	next := exe + ".new"
	if err := r.download(ctx, portableSuffix, next); err != nil {
		return err
	}
	if err := replace(exe, next); err != nil {
		_ = os.Remove(next)
		return err
	}
	cmd := exec.Command(exe, os.Args[1:]...)
	cmd.Env = append(os.Environ(), waitEnv+"="+strconv.Itoa(os.Getpid()))
	return cmd.Start()
}

// runInstaller asks for the administrator rights, then leaves the installer
// waiting for the app to close. It starts the app again when done, see
// build/windows/installer/project.nsi.
func runInstaller(ctx context.Context, r Release, dir string) error {
	setup := filepath.Join(os.TempDir(), "bananats-update.exe")
	if err := r.download(ctx, installerSuffix, setup); err != nil {
		return err
	}
	verb, _ := windows.UTF16PtrFromString("runas")
	file, err := windows.UTF16PtrFromString(setup)
	if err != nil {
		return err
	}
	// NSIS wants /D last and without quotes, even with spaces
	args, err := windows.UTF16PtrFromString("/S /UPDATE /D=" + dir)
	if err != nil {
		return err
	}
	return windows.ShellExecute(0, verb, file, args, nil, windows.SW_SHOWNORMAL)
}

// Finish waits for the previous version to close, then deletes what it left.
func Finish() {
	if pid, err := strconv.Atoi(os.Getenv(waitEnv)); err == nil {
		waitFor(uint32(pid), 15*time.Second)
	}
	_ = os.Unsetenv(waitEnv)
	if exe, err := os.Executable(); err == nil {
		_ = os.Remove(exe + ".old")
	}
	_ = os.Remove(filepath.Join(os.TempDir(), "bananats-update.exe"))
}

func waitFor(pid uint32, timeout time.Duration) {
	process, err := windows.OpenProcess(windows.SYNCHRONIZE, false, pid)
	if err != nil {
		return // already closed
	}
	defer windows.CloseHandle(process)
	_, _ = windows.WaitForSingleObject(process, uint32(timeout.Milliseconds()))
}
