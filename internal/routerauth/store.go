package routerauth

import (
	"bytes"
	"context"
	"crypto/aes"
	"crypto/cipher"
	"crypto/rand"
	"database/sql"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/url"
	"os"
	"path/filepath"
	"sync"

	_ "modernc.org/sqlite"
)

type family struct {
	ID      string
	Epoch   int64
	Member  Member
	Expires int64
	Revoked bool
}
type access struct {
	Family  string
	Expires int64
}
type refresh struct {
	Family string
	Used   bool
}
type lease struct {
	Member   Member
	Verified int64
}
type state struct {
	Schema                        int
	Epoch                         int64
	OrgPath, OrgID, ExpectedOrgID string
	Families                      map[string]family
	Access                        map[string]access
	Refresh                       map[string]refresh
	Members                       map[string]lease
	Logins                        map[string]login
	Credentials                   map[string]credential
}

func emptyState() state {
	return state{Schema: 1, Families: map[string]family{}, Access: map[string]access{}, Refresh: map[string]refresh{}, Members: map[string]lease{}, Logins: map[string]login{}, Credentials: map[string]credential{}}
}

type checkpoint struct {
	Version  int    `json:"version"`
	Instance string `json:"instance"`
	Sequence int64  `json:"sequence"`
	Digest   string `json:"digest"`
}
type Store struct {
	mu     sync.Mutex
	db     *sql.DB
	aead   cipher.AEAD
	locks  []*os.File
	head   string
	closed bool
	// A crash after the independent checkpoint is durable must fail closed.
	afterCheckpoint func() error
}

func decode(data []byte, v any) error {
	d := json.NewDecoder(bytes.NewReader(data))
	d.DisallowUnknownFields()
	if d.Decode(v) != nil || d.Decode(new(any)) != io.EOF {
		return ErrUnavailable
	}
	return nil
}

// Initialize is an explicit new-instance operation, never called by startup.
// An independently backed-up authority is mandatory, not an optional cache.
func Initialize(directory, authority, key string) error {
	s, err := openStore(directory, authority, key, true)
	if err != nil {
		return err
	}
	return s.Close()
}
func OpenStore(directory, authority, key string) (*Store, error) {
	return openStore(directory, authority, key, false)
}
func openStore(directory, authority, keyFile string, initialize bool) (_ *Store, result error) {
	key, err := privateRead(keyFile, 32)
	if err != nil || len(key) != 32 {
		return nil, ErrUnavailable
	}
	defer clear(key)
	block, err := aes.NewCipher(key)
	if err != nil {
		return nil, ErrUnavailable
	}
	aead, err := cipher.NewGCM(block)
	if err != nil {
		return nil, ErrUnavailable
	}
	if initialize {
		if privateDir(directory, true) != nil || privateDir(authority, true) != nil {
			return nil, ErrUnavailable
		}
	} else if privateDir(directory, false) != nil || privateDir(authority, false) != nil {
		return nil, ErrContinuity
	}
	directory, err = filepath.EvalSymlinks(directory)
	if err != nil {
		return nil, ErrUnavailable
	}
	authority, err = filepath.EvalSymlinks(authority)
	if err != nil {
		return nil, ErrUnavailable
	}
	for _, pair := range [][2]string{{directory, authority}, {authority, directory}} {
		rel, err := filepath.Rel(pair[0], pair[1])
		if err != nil || rel == "." || filepath.IsLocal(rel) {
			return nil, ErrContinuity
		}
	}
	s := &Store{aead: aead, head: filepath.Join(authority, "head.json")}
	defer func() {
		if result != nil {
			_ = s.Close()
		}
	}()
	for _, path := range []string{filepath.Join(directory, "writer.lock"), filepath.Join(authority, "writer.lock")} {
		lock, err := writerLock(path)
		if err != nil {
			return nil, err
		}
		s.locks = append(s.locks, lock)
	}
	path := filepath.Join(directory, "auth.sqlite3")
	if initialize {
		if _, err := os.Lstat(s.head); !errors.Is(err, os.ErrNotExist) {
			return nil, ErrContinuity
		}
		f, err := exclusiveFile(path)
		if err != nil {
			return nil, ErrContinuity
		}
		_ = f.Close()
	} else if privateFile(path) != nil || privateFile(s.head) != nil {
		return nil, ErrContinuity
	}
	for _, suffix := range []string{"-wal", "-shm"} {
		if err := privateFile(path + suffix); err != nil && !errors.Is(err, os.ErrNotExist) {
			return nil, ErrUnavailable
		}
	}
	params := url.Values{"_pragma": {"busy_timeout(5000)", "synchronous(FULL)"}, "_txlock": {"immediate"}}
	s.db, err = sql.Open("sqlite", (&url.URL{Scheme: "file", Path: path, RawQuery: params.Encode()}).String())
	if err != nil {
		return nil, ErrUnavailable
	}
	s.db.SetMaxOpenConns(1)
	if initialize {
		id, err := randomToken()
		if err != nil {
			return nil, err
		}
		sealed, err := s.seal(emptyState(), id, 0)
		if err != nil {
			return nil, err
		}
		tx, err := s.db.Begin()
		if err != nil {
			return nil, ErrUnavailable
		}
		defer tx.Rollback()
		if _, err = tx.Exec(`CREATE TABLE snapshot(singleton INTEGER PRIMARY KEY CHECK(singleton=1), instance TEXT NOT NULL, sequence INTEGER NOT NULL, sealed BLOB NOT NULL); PRAGMA application_id=1129465138; PRAGMA user_version=1`); err != nil {
			return nil, ErrUnavailable
		}
		if _, err = tx.Exec("INSERT INTO snapshot VALUES(1,?,0,?)", id, sealed); err != nil {
			return nil, ErrUnavailable
		}
		if s.writeHead(checkpoint{1, id, 0, digest(string(sealed))}) != nil {
			return nil, ErrContinuity
		}
		if tx.Commit() != nil {
			return nil, ErrContinuity
		}
	}
	if _, _, err := s.load(context.Background()); err != nil {
		return nil, err
	}
	return s, nil
}
func (s *Store) Close() error {
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.closed {
		return nil
	}
	s.closed = true
	var err error
	if s.db != nil {
		err = s.db.Close()
	}
	for _, f := range s.locks {
		if e := f.Close(); e != nil {
			err = e
		}
	}
	if err != nil {
		return ErrUnavailable
	}
	return nil
}
func (s *Store) seal(d state, instance string, seq int64) ([]byte, error) {
	data, err := json.Marshal(d)
	if err != nil || len(data) > 8*1024*1024 {
		return nil, ErrUnavailable
	}
	defer clear(data)
	nonce := make([]byte, s.aead.NonceSize())
	if _, err = rand.Read(nonce); err != nil {
		return nil, ErrUnavailable
	}
	return s.aead.Seal(nonce, nonce, data, []byte(fmt.Sprintf("router-auth:1:%s:%d", instance, seq))), nil
}
func (s *Store) load(ctx context.Context) (state, checkpoint, error) {
	var d state
	var h checkpoint
	if s.closed {
		return d, h, ErrUnavailable
	}
	var version, application int
	if s.db.QueryRowContext(ctx, "PRAGMA user_version").Scan(&version) != nil || s.db.QueryRowContext(ctx, "PRAGMA application_id").Scan(&application) != nil || version != 1 || application != 1129465138 {
		return d, h, ErrUnavailable
	}
	data, err := privateRead(s.head, 4096)
	if err != nil || decode(data, &h) != nil || h.Version != 1 || !validToken(h.Instance) || h.Sequence < 0 {
		return d, h, ErrContinuity
	}
	var instance string
	var seq int64
	var sealed []byte
	if s.db.QueryRowContext(ctx, "SELECT instance,sequence,sealed FROM snapshot WHERE singleton=1").Scan(&instance, &seq, &sealed) != nil {
		return d, h, ErrUnavailable
	}
	if instance != h.Instance || seq != h.Sequence || digest(string(sealed)) != h.Digest {
		return d, h, ErrContinuity
	}
	n := s.aead.NonceSize()
	if len(sealed) < n || len(sealed) > 9*1024*1024 {
		return d, h, ErrUnavailable
	}
	plain, err := s.aead.Open(nil, sealed[:n], sealed[n:], []byte(fmt.Sprintf("router-auth:1:%s:%d", instance, seq)))
	if err != nil {
		return d, h, ErrUnavailable
	}
	defer clear(plain)
	if decode(plain, &d) != nil || d.Schema != 1 || d.Families == nil || d.Access == nil || d.Refresh == nil || d.Members == nil || d.Logins == nil || d.Credentials == nil {
		return d, h, ErrUnavailable
	}
	return d, h, nil
}
func (s *Store) view(ctx context.Context, f func(*state) error) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	d, _, err := s.load(ctx)
	if err != nil {
		return err
	}
	return f(&d)
}
func (s *Store) update(ctx context.Context, f func(*state) error) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	d, h, err := s.load(ctx)
	if err != nil {
		return err
	}
	if err = f(&d); err != nil {
		return err
	}
	h.Sequence++
	sealed, err := s.seal(d, h.Instance, h.Sequence)
	if err != nil {
		return err
	}
	h.Digest = digest(string(sealed))
	tx, err := s.db.BeginTx(ctx, nil)
	if err != nil {
		return ErrUnavailable
	}
	defer tx.Rollback()
	if _, err = tx.ExecContext(ctx, "UPDATE snapshot SET sequence=?,sealed=? WHERE singleton=1", h.Sequence, sealed); err != nil {
		return ErrUnavailable
	}
	if s.writeHead(h) != nil {
		eventWarn(EventStoreContinuity, "stage", "checkpoint")
		return ErrContinuity
	}
	if s.afterCheckpoint != nil {
		if err = s.afterCheckpoint(); err != nil {
			return err
		}
	}
	if tx.Commit() != nil {
		eventWarn(EventStoreContinuity, "stage", "commit")
		return ErrContinuity
	}
	return nil
}
func (s *Store) writeHead(h checkpoint) error {
	data, _ := json.Marshal(h)
	return atomicPrivate(s.head, data)
}
