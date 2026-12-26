package main

import (
	"errors"
	"os"
	"path/filepath"
	"syscall"
)

// checkLocalStatePath accepts a folder of its own, reached without links that
// anybody but the system's administrator could have made.
func checkLocalStatePath(path string) (string, error) {
	full, err := filepath.Abs(path)
	if err != nil {
		return "", err
	}
	home, _ := os.UserHomeDir()
	if full == "/" || full == filepath.Clean(home) {
		return "", errors.New("use a dedicated private network state folder")
	}
	for current := full; current != "/"; current = filepath.Dir(current) {
		info, err := os.Lstat(current)
		if os.IsNotExist(err) {
			continue
		}
		if err != nil {
			return "", err
		}
		if info.Mode()&os.ModeSymlink == 0 {
			continue
		}
		if owner, ok := info.Sys().(*syscall.Stat_t); !ok || owner.Uid != 0 {
			return "", errors.New("network state cannot traverse redirecting paths")
		}
	}
	return full, nil
}

func protectStateDirectory(path string) error {
	full, err := checkLocalStatePath(path)
	if err != nil {
		return err
	}
	if err = os.MkdirAll(full, 0700); err != nil {
		return err
	}
	return os.Chmod(full, 0700)
}
