//go:build unix

package routerauth

import (
	"io"
	"os"
	"path/filepath"
	"syscall"

	"golang.org/x/sys/unix"
)

func owned(info os.FileInfo) bool {
	stat, ok := info.Sys().(*syscall.Stat_t)
	return ok && stat.Uid == uint32(os.Geteuid())
}

func validateSocketDirectory(path string) error {
	i, err := os.Lstat(path)
	if err != nil || !i.IsDir() || !owned(i) || i.Mode().Perm()&0027 != 0 {
		return ErrUnavailable
	}
	return nil
}
func privateDir(path string, create bool) error {
	if create {
		if err := os.MkdirAll(path, 0700); err != nil {
			return ErrUnavailable
		}
	}
	i, err := os.Lstat(path)
	if err != nil || !i.IsDir() || i.Mode().Perm() != 0700 || !owned(i) {
		return ErrUnavailable
	}
	return nil
}
func privateFile(path string) error {
	i, err := os.Lstat(path)
	if err != nil {
		return err
	}
	if !i.Mode().IsRegular() || i.Mode().Perm() != 0600 || !owned(i) {
		return ErrUnavailable
	}
	return nil
}
func privateRead(path string, limit int64) ([]byte, error) {
	if err := privateFile(path); err != nil {
		return nil, err
	}
	f, err := os.OpenFile(path, os.O_RDONLY|unix.O_NOFOLLOW, 0)
	if err != nil {
		return nil, ErrUnavailable
	}
	defer f.Close()
	b, err := io.ReadAll(io.LimitReader(f, limit+1))
	if err != nil || int64(len(b)) > limit {
		return nil, ErrUnavailable
	}
	return b, nil
}
func exclusiveFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_RDWR|os.O_CREATE|os.O_EXCL|unix.O_NOFOLLOW, 0600)
}
func writerLock(path string) (*os.File, error) {
	f, err := os.OpenFile(path, os.O_RDWR|os.O_CREATE|unix.O_NOFOLLOW, 0600)
	if err != nil {
		return nil, ErrUnavailable
	}
	if privateFile(path) != nil || unix.Flock(int(f.Fd()), unix.LOCK_EX|unix.LOCK_NB) != nil {
		_ = f.Close()
		return nil, ErrUnavailable
	}
	return f, nil
}
func atomicPrivate(path string, data []byte) error {
	id, err := randomToken()
	if err != nil {
		return err
	}
	stage := filepath.Join(filepath.Dir(path), ".auth-stage-"+id)
	f, err := exclusiveFile(stage)
	if err != nil {
		return ErrUnavailable
	}
	defer os.Remove(stage)
	if _, err = f.Write(data); err != nil {
		_ = f.Close()
		return ErrUnavailable
	}
	if err = f.Sync(); err != nil {
		_ = f.Close()
		return ErrUnavailable
	}
	if f.Close() != nil || os.Rename(stage, path) != nil {
		return ErrUnavailable
	}
	dir, err := os.Open(filepath.Dir(path))
	if err != nil {
		return ErrUnavailable
	}
	defer dir.Close()
	if dir.Sync() != nil {
		return ErrUnavailable
	}
	return nil
}
