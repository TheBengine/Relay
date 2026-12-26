package main

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"syscall"

	"golang.org/x/sys/windows"
)

func checkLocalStatePath(path string) (string, error) {
	// Rust canonicalizes Windows paths using this verbatim local-drive prefix.
	// Normalize only the two explicitly permitted drive forms, never UNC/device
	// namespaces or an arbitrary extended path supplied by a caller.
	if len(path) >= 7 && path[:4] == `\\?\` && (strings.EqualFold(path[4:7], `C:\`) || strings.EqualFold(path[4:7], `D:\`)) {
		path = path[4:]
	}
	full, err := filepath.Abs(path)
	if err != nil {
		return "", err
	}
	if len(full) < 4 || (strings.ToUpper(full[:3]) != "C:\\" && strings.ToUpper(full[:3]) != "D:\\") {
		return "", errors.New("network state must stay on local C: or D: storage")
	}
	root, err := windows.UTF16PtrFromString(full[:3])
	if err != nil {
		return "", err
	}
	if windows.GetDriveType(root) == windows.DRIVE_REMOTE {
		return "", errors.New("network state must use local storage")
	}
	if len(full) == 3 {
		return "", errors.New("use a dedicated private network state folder")
	}
	for _, protected := range []string{os.Getenv("USERPROFILE"), os.Getenv("LOCALAPPDATA"), os.Getenv("APPDATA"), os.Getenv("SystemRoot"), os.Getenv("ProgramFiles")} {
		if protected != "" && strings.EqualFold(filepath.Clean(full), filepath.Clean(protected)) {
			return "", errors.New("use a dedicated private network state folder")
		}
	}
	paths := []string{}
	for current := full; ; {
		paths = append(paths, current)
		next := filepath.Dir(current)
		if next == current {
			break
		}
		current = next
	}
	for i := len(paths) - 1; i >= 0; i-- {
		info, err := os.Lstat(paths[i])
		if os.IsNotExist(err) {
			continue
		}
		if err != nil {
			return "", err
		}
		reparse := false
		if attributes, ok := info.Sys().(*syscall.Win32FileAttributeData); ok {
			reparse = attributes.FileAttributes&windows.FILE_ATTRIBUTE_REPARSE_POINT != 0
		}
		if info.Mode()&os.ModeSymlink != 0 || reparse {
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
	var token windows.Token
	if err = windows.OpenProcessToken(windows.CurrentProcess(), windows.TOKEN_QUERY, &token); err != nil {
		return err
	}
	defer token.Close()
	user, err := token.GetTokenUser()
	if err != nil {
		return err
	}
	descriptor, err := windows.SecurityDescriptorFromString("D:P(A;OICI;FA;;;" + user.User.Sid.String() + ")(A;OICI;FA;;;SY)")
	if err != nil {
		return err
	}
	acl, _, err := descriptor.DACL()
	if err != nil {
		return err
	}
	return windows.SetNamedSecurityInfo(full, windows.SE_FILE_OBJECT, windows.DACL_SECURITY_INFORMATION|windows.PROTECTED_DACL_SECURITY_INFORMATION, nil, nil, acl, nil)
}
