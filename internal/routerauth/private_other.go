//go:build !unix

package routerauth

import "os"

func validateSocketDirectory(string) error { return ErrUnavailable }

func privateDir(string, bool) error             { return ErrUnavailable }
func privateFile(string) error                  { return ErrUnavailable }
func privateRead(string, int64) ([]byte, error) { return nil, ErrUnavailable }
func exclusiveFile(string) (*os.File, error)    { return nil, ErrUnavailable }
func writerLock(string) (*os.File, error)       { return nil, ErrUnavailable }
func atomicPrivate(string, []byte) error        { return ErrUnavailable }
